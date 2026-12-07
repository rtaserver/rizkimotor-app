import { formatRupiah } from "./products";
import { ReceiptPaper } from "./ReceiptPaper";
import { saleReceiptBlocks } from "./receiptBlocks";
import { formatDate } from "./ui";
import type { Sale, SaleSummary } from "./sales";
import type { Settings } from "./settings";

export function ReceiptView({
  sale,
  settings,
}: {
  sale: Sale;
  settings: Settings | null;
}) {
  return <ReceiptPaper blocks={saleReceiptBlocks(sale, settings)} />;
}

export function SaleRow({
  sale,
  onOpen,
}: {
  sale: SaleSummary;
  onOpen: (id: number) => void;
}) {
  return (
    <tr>
      <td>
        <button type="button" className="card-link mono" onClick={() => onOpen(sale.id)}>
          {sale.invoice}
        </button>
      </td>
      <td>{sale.cashierName}</td>
      <td>{sale.customerName ?? "-"}</td>
      <td className="num">{sale.itemCount}</td>
      <td className="num">{formatRupiah(sale.total)}</td>
      <td className="num nowrap">{formatDate(sale.createdAt)}</td>
    </tr>
  );
}
