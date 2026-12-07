import type { ReceiptBlock } from "./receiptBlocks";

/** Lebar kertas struk dalam piksel CSS (sekitar 58 mm pada 150 dpi). */
const PAPER_WIDTH = 384;
const PADDING_X = 20;
const PADDING_Y = 20;
const FONT_STACK = '"Cascadia Mono", "JetBrains Mono", Consolas, ui-monospace, monospace';
const INK = "#111111";
const MUTED = "#555555";
const LINE = "#999999";

type FontSpec = { css: string; size: number; line: number };

const FONT = {
  store: { css: `800 17px ${FONT_STACK}`, size: 17, line: 22 },
  heading: { css: `700 13px ${FONT_STACK}`, size: 13, line: 20 },
  body: { css: `13px ${FONT_STACK}`, size: 13, line: 18 },
  small: { css: `12px ${FONT_STACK}`, size: 12, line: 17 },
  item: { css: `600 13px ${FONT_STACK}`, size: 13, line: 18 },
  total: { css: `700 14px ${FONT_STACK}`, size: 14, line: 20 },
};

type TextOp = {
  type: "text";
  x: number;
  y: number;
  text: string;
  align: "left" | "right" | "center";
  font: string;
  color: string;
};
type LineOp = { type: "line"; y: number };
type DrawOp = TextOp | LineOp;

let measureCanvas: HTMLCanvasElement | null = null;

function measure(font: string, text: string): number {
  if (!measureCanvas) measureCanvas = document.createElement("canvas");
  const context = measureCanvas.getContext("2d");
  if (!context) return text.length * 7;
  context.font = font;
  return context.measureText(text).width;
}

/** Memecah teks menjadi beberapa baris yang muat pada lebar tertentu. */
function wrapText(text: string, font: string, maxWidth: number): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  if (words.length === 0) return [""];
  const lines: string[] = [];
  let current = "";
  for (const word of words) {
    const next = current ? `${current} ${word}` : word;
    if (!current || measure(font, next) <= maxWidth) {
      current = next;
      continue;
    }
    lines.push(current);
    current = word;
  }
  lines.push(current);
  return lines;
}

function pushText(
  ops: DrawOp[],
  text: string,
  font: FontSpec,
  align: "left" | "right" | "center",
  x: number,
  top: number,
  color: string,
) {
  ops.push({ type: "text", x, y: top + font.size, text, align, font: font.css, color });
}

function layoutReceipt(blocks: ReceiptBlock[]): { ops: DrawOp[]; height: number } {
  const ops: DrawOp[] = [];
  const left = PADDING_X;
  const right = PAPER_WIDTH - PADDING_X;
  const center = PAPER_WIDTH / 2;
  const contentWidth = right - left;
  let y = PADDING_Y;

  for (const block of blocks) {
    switch (block.kind) {
      case "store": {
        for (const line of wrapText(block.name, FONT.store.css, contentWidth)) {
          pushText(ops, line, FONT.store, "center", center, y, INK);
          y += FONT.store.line;
        }
        for (const detail of block.details) {
          for (const line of wrapText(detail, FONT.small.css, contentWidth)) {
            pushText(ops, line, FONT.small, "center", center, y, MUTED);
            y += FONT.small.line;
          }
        }
        break;
      }
      case "heading": {
        for (const line of wrapText(block.text, FONT.heading.css, contentWidth)) {
          pushText(ops, line, FONT.heading, "center", center, y, INK);
          y += FONT.heading.line;
        }
        break;
      }
      case "rows": {
        for (const row of block.rows) {
          const font = row.total ? FONT.total : row.small ? FONT.small : FONT.body;
          const color = row.small && !row.total ? MUTED : INK;
          const gap = 10;
          const labelWidth = measure(font.css, row.label);
          const valueWidth = Math.max(contentWidth - labelWidth - gap, contentWidth * 0.35);
          const valueLines = wrapText(row.value, font.css, valueWidth);
          const baseline = y + font.size;
          pushText(ops, row.label, font, "left", left, y, color);
          valueLines.forEach((line, index) => {
            ops.push({
              type: "text",
              x: right,
              y: baseline + index * font.line,
              text: line,
              align: "right",
              font: font.css,
              color,
            });
          });
          y += valueLines.length * font.line;
        }
        break;
      }
      case "items": {
        for (const item of block.items) {
          for (const line of wrapText(item.name, FONT.item.css, contentWidth)) {
            pushText(ops, line, FONT.item, "left", left, y, INK);
            y += FONT.item.line;
          }
          const amountWidth = measure(FONT.small.css, item.amount);
          const qtyLines = wrapText(item.qtyPrice, FONT.small.css, contentWidth - amountWidth - 8);
          qtyLines.forEach((line) => {
            pushText(ops, line, FONT.small, "left", left, y, MUTED);
            y += FONT.small.line;
          });
          ops.push({
            type: "text",
            x: right,
            y: y - FONT.small.line + FONT.small.size,
            text: item.amount,
            align: "right",
            font: FONT.small.css,
            color: MUTED,
          });
          y += 4;
        }
        break;
      }
      case "note": {
        for (const line of wrapText(block.text, FONT.small.css, contentWidth)) {
          pushText(ops, line, FONT.small, "left", left, y, MUTED);
          y += FONT.small.line;
        }
        break;
      }
      case "divider": {
        y += 6;
        ops.push({ type: "line", y });
        y += 7;
        break;
      }
      case "footer": {
        for (const line of wrapText(block.text, FONT.small.css, contentWidth)) {
          pushText(ops, line, FONT.small, "center", center, y, MUTED);
          y += FONT.small.line;
        }
        break;
      }
    }
  }

  return { ops, height: y + PADDING_Y - 10 };
}

export type ReceiptPngOptions = {
  /** Skala gambar agar teks tetap tajam, bawaan 2. */
  scale?: number;
};

/** Menggambar struk menjadi gambar PNG (data URL). */
export function renderReceiptPng(blocks: ReceiptBlock[], options: ReceiptPngOptions = {}): string {
  const scale = Math.max(1, options.scale ?? 2);
  const { ops, height } = layoutReceipt(blocks);
  const canvas = document.createElement("canvas");
  canvas.width = PAPER_WIDTH * scale;
  canvas.height = Math.ceil(height * scale);
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Gambar struk tidak dapat dibuat.");
  context.fillStyle = "#ffffff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.scale(scale, scale);
  context.textBaseline = "alphabetic";
  for (const op of ops) {
    if (op.type === "line") {
      context.beginPath();
      context.setLineDash([3, 3]);
      context.strokeStyle = LINE;
      context.lineWidth = 1;
      context.moveTo(PADDING_X, op.y);
      context.lineTo(PAPER_WIDTH - PADDING_X, op.y);
      context.stroke();
      continue;
    }
    context.font = op.font;
    context.fillStyle = op.color;
    context.textAlign = op.align;
    context.fillText(op.text, op.x, op.y);
  }
  return canvas.toDataURL("image/png");
}
