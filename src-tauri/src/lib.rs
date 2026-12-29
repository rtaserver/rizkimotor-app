mod apk;
mod auth;
mod backup;
mod bluetooth;
mod customers;
mod database;
mod debts;
mod firebase;
mod instance;
mod printer;
mod products;
mod purchases;
mod realtime;
mod reports;
mod sales;
mod search;
mod settings;
mod stock;
mod sync;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(apk::init()).plugin(bluetooth::init());
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());
    let builder = builder.invoke_handler(tauri::generate_handler![
        apk::apk_update_install,
        backup::backup_list,
        backup::backup_create,
        backup::backup_restore,
        auth::auth_status,
        auth::setup_owner,
        auth::login,
        auth::logout,
        auth::list_users,
        auth::create_user,
        auth::update_user,
        auth::set_user_active,
        auth::change_my_password,
        auth::update_my_avatar,
        products::list_categories,
        products::create_category,
        products::update_category,
        products::delete_category,
        products::list_categories_with_counts,
        products::list_products,
        products::create_product,
        products::update_product,
        products::delete_product,
        products::create_products_from_purchase,
        products::adjust_stock,
        products::list_stock_movements,
        products::list_cashier_products,
        customers::list_customers,
        customers::create_customer,
        customers::update_customer,
        customers::deactivate_customer,
        debts::list_debts,
        debts::debt_summary,
        debts::pay_debt,
        debts::print_debt_receipt,
        sales::checkout,
        sales::save_sale_draft,
        sales::list_sale_drafts,
        sales::delete_sale_draft,
        sales::list_sales,
        sales::get_sale_detail,
        sales::today_summary,
        sales::dashboard_stats,
        sales::print_receipt,
        purchases::list_purchase_orders,
        purchases::get_purchase_order,
        purchases::save_purchase_order,
        purchases::mark_purchase_ordered,
        purchases::receive_purchase_order,
        purchases::delete_purchase_order,
        reports::sales_report,
        reports::sales_report_rows,
        reports::save_report_csv,
        reports::open_report_folder,
        reports::reset_sales_history,
        database::database_status,
        database::database_config,
        database::database_test,
        database::database_save,
        database::database_sync_now,
        database::database_sync_failures,
        database::database_retry_failed,
        database::database_schema_sql,
        settings::get_settings,
        settings::save_settings,
        settings::list_printers,
        settings::list_bluetooth_printers,
        settings::test_print,
        printer::print_label,
    ]);

    // State didaftarkan sebelum event loop berjalan. Di Android, webview dibuat
    // oleh activity dan sudah bisa memanggil command sebelum Rust sampai ke
    // RunEvent::Ready, sehingga inisialisasi di Builder::setup memunculkan galat
    // "state not managed for field `state` on command `auth_status`".
    let context = tauri::generate_context!();
    // Desktop: satu-satunya kunci diambil sebelum jendela dan webview dibuat,
    // sehingga peluncuran kedua tidak sempat memuat UI atau memanggil IPC.
    #[cfg(desktop)]
    instance::acquire_before_build(context.config())
        .unwrap_or_else(|err| instance::report_lock_failure(err));
    let app = builder.build(context).expect("gagal menyiapkan aplikasi");
    // Android: folder data hanya diketahui dari app handle (`dirs::data_dir()`
    // bisa kosong), jadi satu-satunya kunci diambil di sini — tetap sebelum
    // database dibuka.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    instance::acquire_from_app(app.handle())
        .unwrap_or_else(|err| instance::report_lock_failure(err));
    let state = auth::AppState::open(app.handle()).expect("gagal membuka database aplikasi");
    app.manage(state);
    backup::start_daily(app.handle().clone());
    database::start_sync(app.handle().clone());
    realtime::start(app.handle().clone());

    app.run(|_, _| {});
}
