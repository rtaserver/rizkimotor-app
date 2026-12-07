import { ReceiptPaper } from "./ReceiptPaper";
import { debtReceiptBlocks } from "./receiptBlocks";
import type { Debt } from "./debts";
import type { Settings } from "./settings";

export function DebtReceiptView({
  debt,
  settings,
}: {
  debt: Debt;
  settings: Settings | null;
}) {
  return <ReceiptPaper blocks={debtReceiptBlocks(debt, settings)} />;
}
