//! 入口的进程状态与界面服务的可用性相互独立。
use crate::{
    activity,
    home::Home,
    launch,
    registry::{self, Result},
    toggle::{Host, SystemHost},
};
use std::{
    io,
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use ureq::http::Uri;

pub fn open(
    home: &Home,
    id: &str,
    open_url: impl FnOnce(&str) -> std::result::Result<(), String>,
) -> Result<()> {
    open_with(home, &SystemHost, id, Duration::from_secs(30), open_url)
}

fn resolve(uri: &Uri, deadline: Instant) -> io::Result<Vec<SocketAddr>> {
    let host = uri.host().expect("已校验主机名").trim_matches(['[', ']']);
    let port = uri
        .port_u16()
        .unwrap_or(if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        });
    if let Ok(ip) = host.parse() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    // 系统 DNS 查询没有超时参数，不能让它拖过本次打开的期限。
    let host = host.to_owned();
    let (tx, rx) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let result = (host, port).to_socket_addrs().map(Iterator::collect);
        // 到期后调用方已离开，无需再交付结果。
        let _ = tx.send(result);
    })?;
    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|e| io::Error::other(format!("解析主机名失败：{e}")))?
}

fn reachable(uri: &Uri, addresses: &mut Vec<SocketAddr>, deadline: Instant) -> io::Result<()> {
    if addresses.is_empty() {
        *addresses = resolve(uri, deadline)?;
    }
    let mut error = io::Error::other("没有可用地址");
    for addr in addresses {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(addr, remaining.min(Duration::from_secs(1))) {
            Ok(_) => return Ok(()),
            Err(e) => error = e,
        }
    }
    Err(error)
}

fn open_with(
    home: &Home,
    host: &dyn Host,
    id: &str,
    timeout: Duration,
    open_url: impl FnOnce(&str) -> std::result::Result<(), String>,
) -> Result<()> {
    let app = registry::info(home, id)?;
    let path = app.dir.join("aineo.toml");
    let ui = app
        .manifest
        .ui
        .ok_or_else(|| registry::invalid(&path, format!("软件「{id}」没有声明界面地址")))?;
    let uri = ui.uri().map_err(|e| registry::invalid(&path, e))?;
    let url = &ui.url;
    let deadline = Instant::now() + timeout;
    let mut addresses = Vec::new();
    let mut probe = || reachable(&uri, &mut addresses, deadline);
    let timed_out = |e: io::Error| {
        registry::invalid(
            &path,
            format!("软件「{id}」的界面 {url} 连接超时：{e}，可在运行日志中查看原因"),
        )
    };
    if let Err(e) = probe() {
        if Instant::now() >= deadline {
            return Err(timed_out(e));
        }
        let running = launch::try_status_with_host(home, host, id)?.is_running();
        if !running {
            activity::record_result(home, id, "launch", host.launch(home, id))?;
        }
        while let Err(e) = probe() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            thread::sleep(remaining.min(Duration::from_millis(200)));
            if Instant::now() >= deadline {
                return Err(timed_out(e));
            }
        }
        if !running && ui.auto_open {
            return Ok(());
        }
    }
    open_url(url)
        .map_err(|e| registry::invalid(&path, format!("无法打开软件「{id}」的界面 {url}：{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fixtures::app, toggle::tests::Fake};
    use std::{cell::OnceCell, net::TcpListener, rc::Rc};

    const WAIT: Duration = Duration::from_secs(5);
    fn listener() -> TcpListener {
        TcpListener::bind("127.0.0.1:0").unwrap()
    }
    fn declaration(addr: SocketAddr) -> String {
        format!("[ui]\nurl='http://{addr}/manage?q=1'\n")
    }
    fn server(addr: SocketAddr) -> (Fake, Rc<OnceCell<TcpListener>>) {
        let mut host = Fake::new(false, false);
        let ready = Rc::new(OnceCell::new());
        let socket = ready.clone();
        host.on_launch = Some(Box::new(move || {
            socket.set(TcpListener::bind(addr).unwrap()).unwrap()
        }));
        (host, ready)
    }

    #[test]
    fn 服务可用时直接打开() {
        // 场景：入口没运行但端口已通，直接打开原地址，不留下启动动态。
        let service = listener();
        let addr = service.local_addr().unwrap();
        let (_tmp, h, _) = app(&declaration(addr));
        let mut opened = String::new();
        open_with(&h, &Fake::new(false, false), "demo", WAIT, |url| {
            opened = url.to_owned();
            Ok(())
        })
        .unwrap();
        assert_eq!(opened, format!("http://{addr}/manage?q=1"));
        assert!(activity::recent(&h, 10).unwrap().is_empty());
    }

    #[test]
    fn 主机解析后逐个尝试且保留网址() {
        // 场景：localhost 可能解析为多个地址，只有 IPv4 在监听，路径中的 @ 和查询参数原样交给调用方。
        let service = listener();
        let port = service.local_addr().unwrap().port();
        let url = format!("https://localhost:{port}/@demo?a=1&b=2");
        let (_tmp, h, _) = app(&format!("[ui]\nurl='{url}'"));
        let e = open_with(&h, &Fake::new(false, false), "demo", WAIT, |value| {
            assert_eq!(value, url);
            Err("无法调用浏览器".into())
        })
        .unwrap_err()
        .to_string();
        assert!(
            e.contains("demo") && e.contains(&url) && e.contains("无法调用浏览器"),
            "{e}"
        );
        assert!(activity::recent(&h, 10).unwrap().is_empty());
    }

    #[test]
    fn 服务未起时先启动再打开() {
        // 场景：服务和软件都未运行，通过入口启动后端口可连，才打开并留下启动动态。
        let addr = listener().local_addr().unwrap();
        let (_tmp, h, _) = app(&declaration(addr));
        let (host, ready) = server(addr);
        let mut opened = false;
        open_with(&h, &host, "demo", WAIT, |_| {
            assert!(ready.get().is_some());
            TcpStream::connect(addr).unwrap();
            opened = true;
            Ok(())
        })
        .unwrap();
        assert!(opened);
        assert_eq!(activity::recent(&h, 10).unwrap()[0].action, "launch");
    }

    #[test]
    fn 运行中未就绪时只等待() {
        // 场景：入口已在运行，服务稍后才监听，不重复启动且等到可连才打开。
        let addr = listener().local_addr().unwrap();
        let (_tmp, h, _) = app(&declaration(addr));
        let service = thread::spawn(move || {
            thread::sleep(Duration::from_millis(1300));
            TcpListener::bind(addr).unwrap()
        });
        let mut opened = false;
        open_with(&h, &Fake::new(true, false), "demo", WAIT, |_| {
            TcpStream::connect(addr).unwrap();
            opened = true;
            Ok(())
        })
        .unwrap();
        let _socket = service.join().unwrap();
        assert!(opened);
        assert!(activity::recent(&h, 10).unwrap().is_empty());
    }

    #[test]
    fn 软件自己打开界面时不重复打开() {
        // 场景：自开界面的软件首次由 aineo 启动，等待就绪但不重复打开，下次直接打开。
        let addr = listener().local_addr().unwrap();
        let (_tmp, h, _) = app(&format!("{}auto_open=true", declaration(addr)));
        let (host, ready) = server(addr);
        open_with(&h, &host, "demo", WAIT, |_| panic!("重复打开")).unwrap();
        assert!(ready.get().is_some());
        let mut opened = false;
        open_with(&h, &host, "demo", WAIT, |_| {
            opened = true;
            Ok(())
        })
        .unwrap();
        assert!(opened);
    }

    #[test]
    fn 界面一直连不上时报错() {
        // 场景：即使软件会自己打开，启动后端口仍不通，按时提示软件、地址和日志。
        let addr = listener().local_addr().unwrap();
        let (_tmp, h, _) = app(&format!("{}auto_open=true", declaration(addr)));
        let mut host = Fake::new(false, false);
        host.on_launch = Some(Box::new(|| {}));
        let start = Instant::now();
        let e = open_with(&h, &host, "demo", Duration::from_millis(1500), |_| {
            panic!("不应打开")
        })
        .unwrap_err()
        .to_string();
        assert!((Duration::from_millis(1500)..Duration::from_secs(3)).contains(&start.elapsed()));
        assert!(
            e.contains("demo")
                && e.contains(&format!("http://{addr}/manage?q=1"))
                && e.contains("可在运行日志中查看原因"),
            "{e}"
        );
        assert_eq!(activity::recent(&h, 10).unwrap()[0].action, "launch");
    }

    #[test]
    fn 没有界面地址时报错() {
        // 场景：清单没声明界面，明确提示缺少地址，不启动或打开网址。
        let (_tmp, h, _) = app("");
        let e = open_with(&h, &Fake::new(false, false), "demo", WAIT, |_| {
            panic!("不应打开")
        })
        .unwrap_err();
        assert!(e.to_string().contains("没有声明界面地址"));
    }
}
