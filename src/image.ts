export type ImageReadOptions = {
  /** Sisi terpanjang gambar setelah diperkecil, dalam piksel. */
  maxSize?: number;
  /** Batas ukuran berkas asli, dalam byte. */
  maxBytes?: number;
};

const DEFAULT_MAX_SIZE = 384;
const DEFAULT_MAX_BYTES = 12_000_000;

/** Membaca berkas gambar dari galeri lalu memperkecilnya menjadi data URL JPEG. */
export function readCompressedImage(file: File, options: ImageReadOptions = {}): Promise<string> {
  const maxSize = options.maxSize ?? DEFAULT_MAX_SIZE;
  const maxBytes = options.maxBytes ?? DEFAULT_MAX_BYTES;
  return new Promise((resolve, reject) => {
    // Sebagian pengelola berkas Android tidak mengirim tipe MIME, jadi berkas tanpa tipe tetap dicoba.
    if (file.type && !file.type.startsWith("image/")) {
      reject(new Error("Pilih berkas gambar (JPG atau PNG)."));
      return;
    }
    if (file.size > maxBytes) {
      reject(new Error(`Ukuran foto maksimal ${Math.floor(maxBytes / 1_000_000)} MB.`));
      return;
    }
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Foto tidak dapat dibaca. Coba pilih foto lain."));
    reader.onload = () => {
      const image = new Image();
      image.onerror = () => reject(new Error("Foto tidak dapat diproses. Gunakan foto JPG atau PNG."));
      image.onload = () => {
        try {
          const scale = Math.min(1, maxSize / Math.max(image.width, image.height));
          const width = Math.max(1, Math.round(image.width * scale));
          const height = Math.max(1, Math.round(image.height * scale));
          const canvas = document.createElement("canvas");
          canvas.width = width;
          canvas.height = height;
          const context = canvas.getContext("2d");
          if (!context) {
            reject(new Error("Foto tidak dapat diproses."));
            return;
          }
          context.drawImage(image, 0, 0, width, height);
          resolve(canvas.toDataURL("image/jpeg", 0.85));
        } catch {
          reject(new Error("Foto tidak dapat diproses."));
        }
      };
      image.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  });
}
