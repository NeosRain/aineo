use super::blocking;
use aineo_core::{
    api::{self, Connection, ConnectionInfo},
    home::Home,
};
use tauri::State;

#[tauri::command]
pub async fn list_connections(home: State<'_, Home>) -> Result<Vec<ConnectionInfo>, String> {
    blocking(home, |h| {
        api::list(h, api::secrets(h).as_ref()).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn add_connection(home: State<'_, Home>, conn: Connection) -> Result<(), String> {
    blocking(home, move |h| api::add(h, conn).map_err(|e| e.to_string())).await
}

#[tauri::command]
pub async fn update_connection(home: State<'_, Home>, conn: Connection) -> Result<(), String> {
    blocking(home, move |h| {
        api::update(h, conn).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn remove_connection(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        api::remove(h, api::secrets(h).as_ref(), &id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn set_connection_key(
    home: State<'_, Home>,
    id: String,
    key: String,
) -> Result<(), String> {
    blocking(home, move |h| {
        api::set_key(h, api::secrets(h).as_ref(), &id, &key).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn set_default_connection(home: State<'_, Home>, id: String) -> Result<(), String> {
    blocking(home, move |h| {
        api::set_default(h, &id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn test_connection(home: State<'_, Home>, id: String) -> Result<String, String> {
    blocking(home, move |h| {
        api::test(h, api::secrets(h).as_ref(), &id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn app_connection(
    home: State<'_, Home>,
    id: String,
) -> Result<Option<api::AppOptions>, String> {
    blocking(home, move |h| {
        api::app_options(h, &id).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn set_app_connection(
    home: State<'_, Home>,
    id: String,
    choice: String,
) -> Result<(), String> {
    blocking(home, move |h| {
        aineo_core::activity::record_result(
            h,
            &id,
            "set_app_connection",
            api::set_app(h, &id, choice.as_str().into()),
        )
        .map_err(|e| e.to_string())
    })
    .await
}
