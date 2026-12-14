use pakem::prelude::*;
use pakem::testing::TestApp;

async fn setup_search_db(pool: &DatabasePool) {
    let tx = pool.begin_transaction().await.unwrap();
    tx.execute_raw(
        "CREATE TABLE ap_spj_header (
            no_spj TEXT PRIMARY KEY,
            nama_spj TEXT NOT NULL,
            nomor_urut TEXT NOT NULL,
            kode_suplier TEXT NOT NULL,
            status TEXT NOT NULL
        )",
    )
    .await
    .unwrap();
    tx.execute_raw(
        "CREATE TABLE ap_suplier (
            kdsuplier TEXT PRIMARY KEY,
            nama_detail TEXT NOT NULL
        )",
    )
    .await
    .unwrap();
    tx.execute_raw(
        "CREATE TABLE ap_spj_detail (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            no_spj TEXT NOT NULL,
            no_faktur TEXT NOT NULL,
            nota_beli TEXT NOT NULL
        )",
    )
    .await
    .unwrap();

    tx.execute_raw(
        "INSERT INTO ap_suplier (kdsuplier, nama_detail) VALUES
         ('SUP01', 'PT Obat Pekalongan'),
         ('SUP02', 'CV Alat Medis')",
    )
    .await
    .unwrap();

    tx.execute_raw(
        "INSERT INTO ap_spj_header (no_spj, nama_spj, nomor_urut, kode_suplier, status) VALUES
         ('SPJ-001', 'Belanja 100%_diskon Obat', '001', 'SUP01', 'aktif'),
         ('SPJ-002', 'Belanja 100X_diskon Biasa', '002', 'SUP02', 'aktif'),
         ('SPJ-003', 'Pengadaan Alkes', '003', 'SUP01', 'nonaktif'),
         ('SPJ-004', 'Tagihan Faktur Khusus', '004', 'SUP02', 'aktif')",
    )
    .await
    .unwrap();

    tx.execute_raw(
        "INSERT INTO ap_spj_detail (no_spj, no_faktur, nota_beli) VALUES
         ('SPJ-004', 'FK-RAHASIA-99', 'NB-100')",
    )
    .await
    .unwrap();

    tx.commit().await.unwrap();
}

#[tokio::test]
async fn wp5_search_empty_wildcard_group_and_equivalent_to_where_raw() {
    let app = TestApp::new().await;
    let pool = app.state.db().clone();
    setup_search_db(&pool).await;

    // 1. Kata kunci kosong atau spasi tidak menambah kondisi
    let tx = pool.begin_transaction().await.unwrap();
    let all_rows = tx
        .table("ap_spj_header")
        .where_search(Search::new("   ").columns(["no_spj", "nama_spj"]))
        .get()
        .await
        .unwrap();
    assert_eq!(all_rows.len(), 4);

    // 2. Wildcard % dan _ di-escape: "100%_" hanya cocok SPJ-001, TIDAK cocok SPJ-002 ("100X_")
    let escaped_rows = tx
        .table("ap_spj_header")
        .where_search(Search::new("100%_").columns(["nama_spj"]))
        .get()
        .await
        .unwrap();
    assert_eq!(escaped_rows.len(), 1);
    assert_eq!(escaped_rows[0].string("no_spj").unwrap(), "SPJ-001");

    // 3. Grup OR tidak bocor ke kondisi AND di sebelahnya ("status = 'aktif'")
    // "Pekalongan" ada pada SUP01 yang berstatus aktif (SPJ-001) dan nonaktif (SPJ-003).
    // SPJ-003 TIDAK boleh muncul karena status = 'aktif'.
    let grouped_rows = tx
        .table("ap_spj_header AS h")
        .select("h.no_spj, h.status, s.nama_detail")
        .join("ap_suplier AS s", "h.kode_suplier", "s.kdsuplier")
        .where_eq("h.status", "aktif")
        .where_search(Search::new("Pekalongan").columns(["h.nama_spj", "s.nama_detail"]))
        .get()
        .await
        .unwrap();
    assert_eq!(grouped_rows.len(), 1);
    assert_eq!(grouped_rows[0].string("no_spj").unwrap(), "SPJ-001");

    // 4. Kesetaraan dengan where_raw + EXISTS pada tabel detail
    let via_search = tx
        .table("ap_spj_header AS h")
        .select("h.no_spj")
        .join("ap_suplier AS s", "h.kode_suplier", "s.kdsuplier")
        .where_search(
            Search::new("FK-RAHASIA")
                .columns(["h.no_spj", "h.nama_spj", "h.nomor_urut", "s.nama_detail", "s.kdsuplier"])
                .related("ap_spj_detail AS d", "d.no_spj", "h.no_spj", ["d.no_faktur", "d.nota_beli"]),
        )
        .order_by("h.no_spj", "ASC")
        .get()
        .await
        .unwrap();

    let kw = "%FK-RAHASIA%".to_string();
    let via_raw = tx
        .table("ap_spj_header AS h")
        .select("h.no_spj")
        .join("ap_suplier AS s", "h.kode_suplier", "s.kdsuplier")
        .where_raw(
            "(h.no_spj LIKE ? OR h.nama_spj LIKE ? OR h.nomor_urut LIKE ? OR s.nama_detail LIKE ? OR s.kdsuplier LIKE ? OR EXISTS (SELECT 1 FROM ap_spj_detail AS d WHERE d.no_spj = h.no_spj AND (d.no_faktur LIKE ? OR d.nota_beli LIKE ?)))",
            [
                kw.clone().into(),
                kw.clone().into(),
                kw.clone().into(),
                kw.clone().into(),
                kw.clone().into(),
                kw.clone().into(),
                kw.into(),
            ],
        )
        .order_by("h.no_spj", "ASC")
        .get()
        .await
        .unwrap();

    assert_eq!(via_search.len(), 1);
    assert_eq!(via_search[0].string("no_spj").unwrap(), "SPJ-004");
    assert_eq!(via_search, via_raw);
    tx.commit().await.unwrap();
}
