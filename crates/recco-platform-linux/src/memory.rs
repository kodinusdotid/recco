//! Mengembalikan memori heap yang sudah dibebaskan ke sistem.
//!
//! glibc menyimpan blok yang dibebaskan di arena per thread untuk dipakai lagi, jadi RSS tidak turun setelah rekaman
//! selesai: buffer encoder (VP9 paling besar) tetap terhitung milik Recco. Diukur pada rekaman uji 480p: RSS setelah
//! rekaman WebM 138 MB, setelah `malloc_trim` 70 MB; MP4 88 MB menjadi 73 MB.
#![allow(unsafe_code)]

unsafe extern "C" {
    /// glibc `malloc_trim(3)`: lepaskan halaman bebas di semua arena; mengembalikan 1 bila ada yang dilepas.
    fn malloc_trim(pad: usize) -> i32;
}

/// Lepaskan halaman heap yang tidak terpakai di semua arena malloc. Aman dipanggil dari thread mana pun.
pub(crate) fn trim() {
    // SAFETY: malloc_trim tidak menerima pointer dan aman dipanggil bersamaan dengan malloc/free di thread lain
    // (glibc mengunci tiap arena selama pemangkasan).
    let released = unsafe { malloc_trim(0) };
    tracing::debug!(
        released = released == 1,
        "memori bebas dikembalikan ke sistem"
    );
}
