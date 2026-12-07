import type { ReceiptBlock } from "./receiptBlocks";

/** Tampilan kertas struk dari blok data yang sama dengan ekspor PNG. */
export function ReceiptPaper({ blocks }: { blocks: ReceiptBlock[] }) {
  return (
    <div className="receipt-paper">
      {blocks.map((block, index) => {
        switch (block.kind) {
          case "store":
            return (
              <div key={index} className="r-center">
                <div className="r-store">{block.name}</div>
                {block.details.map((detail, detailIndex) => (
                  <div key={detailIndex} className="r-small">{detail}</div>
                ))}
              </div>
            );
          case "heading":
            return (
              <div key={index} className="r-center" style={{ fontWeight: 700, letterSpacing: "0.08em" }}>
                {block.text}
              </div>
            );
          case "rows":
            return block.rows.map((row, rowIndex) => (
              <div
                key={`${index}-${rowIndex}`}
                className={`r-row${row.small ? " r-small" : ""}${row.total ? " r-total" : ""}`}
              >
                <span>{row.label}</span>
                <span>{row.value}</span>
              </div>
            ));
          case "items":
            return (
              <div key={index} className="r-items">
                {block.items.map((item, itemIndex) => (
                  <div key={`${item.name}-${itemIndex}`} style={{ marginBottom: 4 }}>
                    <div className="r-item-name">{item.name}</div>
                    <div className="r-row r-small">
                      <span>{item.qtyPrice}</span>
                      <span>{item.amount}</span>
                    </div>
                  </div>
                ))}
              </div>
            );
          case "note":
            return <div key={index} className="r-small">{block.text}</div>;
          case "divider":
            return <div key={index} className="r-line" />;
          case "footer":
            return <div key={index} className="r-center r-small">{block.text}</div>;
        }
      })}
    </div>
  );
}
