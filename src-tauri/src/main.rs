#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod mcp;
mod server;
mod state;
mod updater;

use state::AppState;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--mcp") {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let st = AppState::load();
            mcp::run_stdio(st).await;
        });
        return;
    }

    if args.iter().any(|a| a == "--server-only") {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let st = AppState::load();
            println!("Deotix local server running on http://127.0.0.1:8787");
            server::start_server(st).await;
        });
        return;
    }

    let state = AppState::load();
    let srv_state = state.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async move {
            server::start_server(srv_state).await;
        });
    });

    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = tauri::Manager::get_webview_window(app, "main") {
                let _ = win.navigate("http://127.0.0.1:8787/".parse().unwrap());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running Deotix");
}
