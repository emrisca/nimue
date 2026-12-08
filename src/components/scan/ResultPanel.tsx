import type { ResultView } from "../../types/tool";
import type { ScanResult } from "../../types/scan";
import { ResultsTable } from "./ResultsTable";
import { CategorizedListsView } from "./CategorizedListsView";
import { KeyValueTableView } from "./KeyValueTableView";

interface ResultPanelProps {
  resultView: ResultView;
  results: ScanResult[];
  target: string;
  toolName: string;
  emptyMessage?: string;
}

export function ResultPanel({
  resultView,
  results,
  target,
  toolName,
  emptyMessage,
}: ResultPanelProps) {
  if (resultView === "key_value_table") {
    return (
      <KeyValueTableView
        results={results}
        target={target}
        toolName={toolName}
        emptyMessage={emptyMessage}
      />
    );
  }

  if (resultView === "categorized_lists") {
    return (
      <CategorizedListsView
        results={results}
        target={target}
        toolName={toolName}
        emptyMessage={emptyMessage}
      />
    );
  }

  return (
    <ResultsTable
      results={results}
      target={target}
      toolName={toolName}
      emptyMessage={emptyMessage}
    />
  );
}
