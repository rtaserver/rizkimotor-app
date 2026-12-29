import { useEffect, useState } from "react";
import { humanError } from "../errors";
import { IconPrint } from "../icons";
import {
  LABEL_COPIES_MAX,
  LABEL_SIZES,
  labelApi,
  labelInputError,
  labelLineChars,
  labelLines,
  type LabelSize,
} from "../label";
import { settingsApi } from "../settings";
import { digitsOnly, useToast } from "../ui";

export default function LabelPage() {
  const toast = useToast();
  const [text, setText] = useState("");
  const [copies, setCopies] = useState("1");
  const [sizeKey, setSizeKey] = useState<LabelSize["key"]>("besar");
  const [paperWidth, setPaperWidth] = useState(58);
  const [printing, setPrinting] = useState(false);

  useEffect(() => {
    settingsApi
      .get()
      .then((settings) => setPaperWidth(settings.paperWidth))
      .catch(() => {});
  }, []);

  const size = LABEL_SIZES.find((item) => item.key === sizeKey) ?? LABEL_SIZES[1];
  const lineChars = labelLineChars(paperWidth, size.multiplier);
  const lines = labelLines(text, lineChars);
  const copyCount = copies === "" ? 1 : Number(copies);

  const print = async () => {
    const error = labelInputError(text, copyCount);
    if (error) {
      toast("error", error);
      return;
    }
    setPrinting(true);
    try {
      toast("success", await labelApi.print(text.trim(), copyCount, size.multiplier));
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setPrinting(false);
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Cetak Label</h1>
          <p>Cetak label nama untuk ditempel pada barang, langsung ke printer thermal.</p>
        </div>
        <div className="page-actions">
          <button
            type="button"
            className="btn btn-primary"
            onClick={print}
            disabled={printing || !text.trim()}
          >
            <IconPrint size={15} /> {printing ? "Mencetak..." : "Cetak Label"}
          </button>
        </div>
      </header>

      <div className="label-layout">
        <section className="card card-pad">
          <div className="stack">
            <label className="field">
              <span>Teks label</span>
              <textarea
                className="textarea"
                value={text}
                onChange={(event) => setText(event.target.value)}
                placeholder="mis. Supra X"
                rows={3}
              />
              <span className="field-help">
                Boleh beberapa baris. Teks dicetak rata tengah, tebal, dan besar.
              </span>
            </label>
            <label className="field" style={{ maxWidth: 180 }}>
              <span>Jumlah salinan</span>
              <input
                className="input"
                inputMode="numeric"
                value={copies}
                onChange={(event) => setCopies(digitsOnly(event.target.value))}
                placeholder="1"
              />
              <span className="field-help">1 sampai {LABEL_COPIES_MAX} salinan.</span>
            </label>
            <div className="field">
              <span>Ukuran teks</span>
              <div className="filter-pills" role="group" aria-label="Ukuran teks label">
                {LABEL_SIZES.map((item) => (
                  <button
                    key={item.key}
                    type="button"
                    className={item.key === sizeKey ? "active" : ""}
                    onClick={() => setSizeKey(item.key)}
                  >
                    {item.label} ({item.multiplier}x)
                  </button>
                ))}
              </div>
              <span className="field-help">
                Kertas {paperWidth} mm · maksimal {lineChars} karakter per baris.
              </span>
            </div>
          </div>
        </section>

        <section className="card card-pad">
          <h3 className="section-title" style={{ marginBottom: "0.7rem" }}>
            Pratinjau
          </h3>
          <div className={`label-paper label-paper-${paperWidth}`} aria-label="Pratinjau label">
            {lines.length === 0 ? (
              <p className="label-paper-empty">Teks label akan tampil di sini.</p>
            ) : (
              lines.map((line, index) => (
                <div key={index} className={`label-line label-scale-${size.multiplier}`}>
                  {line}
                </div>
              ))
            )}
          </div>
          <p className="small muted" style={{ marginTop: "0.5rem" }}>
            {lines.length > 0
              ? `${copyCount} salinan · ${lines.length} baris · kertas ${paperWidth} mm`
              : `Kertas ${paperWidth} mm`}
          </p>
        </section>
      </div>
    </div>
  );
}
