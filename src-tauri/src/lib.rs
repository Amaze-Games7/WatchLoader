mod updates;
#[macro_use]
mod account;
#[macro_use]
mod device;
#[macro_use]
mod sideload;
#[macro_use]
mod pairing;
#[macro_use]
mod secure_storage;
mod error;
mod install_lock;
mod install_progress;
mod log_export;
mod logging;
mod manual_install;
mod manual_signing;
mod manual_wifi;
mod operation;
mod phone_transport;
pub mod renewal;
mod renewal_commands;
mod renewal_report;
mod wifi_pairing;
mod wifi_rsd;
mod watch_setup;

use crate::{
    account::{
        get_certificates, invalidate_account, list_app_ids,
        logged_in_as, login_new, reset_anisette_state, revoke_certificate,
    },
    device::{
        DeviceInfoMutex, PairingCancelToken, cancel_pairing, list_devices, set_selected_device,
        setup_wifi,
    },
    pairing::{
        delete_stored_rppairing, has_stored_rppairing,
    },
    secure_storage::keyring_available,
    sideload::SideloaderMutex,
};
use tauri::Manager;
use tracing_subscriber::{Layer, Registry, layer::SubscriberExt, util::SubscriberInitExt};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .setup(|app| {
            let frontend_layer = logging::FrontendLoggingLayer::new(app.handle().clone())
                .with_filter(tracing_subscriber::filter::filter_fn(
                    logging::safe_log_metadata,
                ));

            Registry::default()
                // Global privacy gate runs before every sink, even if a sink's
                // diagnostic verbosity is later raised by configuration.
                .with(tracing_subscriber::filter::filter_fn(
                    logging::safe_log_metadata,
                ))
                .with(frontend_layer)
                .init();

            std::panic::set_hook(Box::new(|_| {
                tracing::error!("WatchLoader encountered an internal error");
            }));

            app.manage(DeviceInfoMutex::new(None));
            app.manage(watch_setup::WatchSessions::default());
            app.manage(SideloaderMutex::new(None));
            app.manage(PairingCancelToken::new(None));
            app.manage(wifi_pairing::PairingOperation::new(()));
            app.manage(wifi_pairing::RepairCancellation::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            updates::latest_mitttrack,
            login_new,
            invalidate_account,
            logged_in_as,
            list_devices,
            watch_setup::prepare_watch,
            sideload::watch_sideload_operation,
            set_selected_device,
            setup_wifi,
            get_certificates,
            revoke_certificate,
            list_app_ids,
            reset_anisette_state,
            delete_stored_rppairing,
            log_export::export_logs,
            keyring_available,
            cancel_pairing,
            has_stored_rppairing,
        ])
        .on_window_event(|window, event| {
            if let Some(host) = window.try_state::<renewal::host::Host>() {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        renewal::desktop::request_close(window.app_handle());
                    }
                    tauri::WindowEvent::Focused(true) => host.wake(),
                    _ => {}
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let Some(host) = app.try_state::<renewal::host::Host>() {
                match event {
                    tauri::RunEvent::Resumed => host.wake(),
                    tauri::RunEvent::ExitRequested { api, .. } => {
                        if !renewal::desktop::ready_to_exit(app) {
                            api.prevent_exit();
                            renewal::desktop::request_exit(app);
                        }
                    }
                    tauri::RunEvent::Exit => host.shutdown(),
                    _ => {}
                }
            }
        });
}
