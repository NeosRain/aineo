/// 菜单开着时先存着新内容，全部关上后再放行。
pub(super) struct Hold<T> {
    // 刚关上又打开时，上一次的收尾可能还没执行，所以按次数记。
    open: usize,
    pending: Option<T>,
}

impl<T> Default for Hold<T> {
    fn default() -> Self {
        Self {
            open: 0,
            pending: None,
        }
    }
}

impl<T> Hold<T> {
    pub(super) fn open(&mut self) {
        self.open += 1;
    }

    pub(super) fn offer(&mut self, value: T) -> Option<T> {
        if self.open == 0 {
            return Some(value);
        }
        self.pending = Some(value);
        None
    }

    pub(super) fn close(&mut self) -> Option<T> {
        self.open = self.open.saturating_sub(1);
        if self.open == 0 {
            self.pending.take()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Hold;

    #[test]
    fn 菜单开着时刷新留到关上再换() {
        // 场景：菜单开着时刷新完成，关上后才替换（issue #020）
        let mut hold = Hold::default();
        hold.open();
        assert_eq!(hold.offer("新菜单"), None);
        assert_eq!(hold.close(), Some("新菜单"));
        assert_eq!(hold.close(), None);
    }

    #[test]
    fn 开着期间多次刷新只留最后一次() {
        // 场景：菜单开着时连续刷新，关上只取最后一份（issue #020）
        let mut hold = Hold::default();
        hold.open();
        assert_eq!(hold.offer("第一份"), None);
        assert_eq!(hold.offer("第二份"), None);
        assert_eq!(hold.close(), Some("第二份"));
    }

    #[test]
    fn 菜单关着时立即替换() {
        // 场景：菜单关着时刷新完成，立即替换（issue #020）
        let mut hold = Hold::default();
        assert_eq!(hold.offer("新菜单"), Some("新菜单"));
    }

    #[test]
    fn 没有新内容时关上不替换() {
        // 场景：没有刷新时反复开关菜单，不替换且关后仍能立即刷新（issue #020）
        let mut hold = Hold::default();
        hold.open();
        assert_eq!(hold.close(), None);
        hold.open();
        assert_eq!(hold.close(), None);
        assert_eq!(hold.offer("新菜单"), Some("新菜单"));
    }

    #[test]
    fn 上次关闭的收尾不放行再次打开的菜单() {
        // 场景：菜单刚关上又打开，上一次的收尾才执行，仍留到这次也关上再换（issue #020）
        let mut hold = Hold::default();
        hold.open();
        assert_eq!(hold.offer("新菜单"), None);
        hold.open();
        assert_eq!(hold.close(), None);
        assert_eq!(hold.close(), Some("新菜单"));
    }
}
