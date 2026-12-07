import { describe, expect, it } from "vitest";
import { readCompressedImage } from "./image";

describe("readCompressedImage", () => {
  it("menolak berkas yang jelas bukan gambar", async () => {
    await expect(readCompressedImage(new File(["x"], "catatan.pdf", { type: "application/pdf" }))).rejects.toThrow(
      "Pilih berkas gambar (JPG atau PNG).",
    );
  });

  it("menolak berkas gambar yang terlalu besar", async () => {
    const file = new File([new Uint8Array(10)], "foto.jpg", { type: "image/jpeg" });
    Object.defineProperty(file, "size", { value: 20_000_000 });
    await expect(readCompressedImage(file)).rejects.toThrow("Ukuran foto maksimal 12 MB.");
    await expect(readCompressedImage(file, { maxBytes: 5_000_000 })).rejects.toThrow("Ukuran foto maksimal 5 MB.");
  });
});
