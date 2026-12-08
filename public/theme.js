// Skrip boot tema: dipisah dari index.html agar CSP `script-src 'self'` bisa
// diaktifkan tanpa hash inline. Dimuat sebagai skrip klasik (blocking) supaya
// atribut data-theme sudah terpasang sebelum halaman pertama kali dicat.
(function () {
  try {
    var saved = localStorage.getItem("rizkimotor.theme");
    var theme =
      saved === "dark" || saved === "light"
        ? saved
        : window.matchMedia("(prefers-color-scheme: dark)").matches
          ? "dark"
          : "light";
    document.documentElement.dataset.theme = theme;
  } catch (err) {
    document.documentElement.dataset.theme = "light";
  }
})();
