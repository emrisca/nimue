import { save } from "@tauri-apps/plugin-dialog";
import { writeTextFile } from "@tauri-apps/plugin-fs";
import type { ScanResult } from "../types/scan";
import { isTauriRuntime } from "./tauri";

function escapeCsvField(value: string): string {
  if (value.includes(",") || value.includes('"') || value.includes("\n")) {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return value;
}

export function resultsToCsv(results: ScanResult[]): string {
  const header = [
    "category",
    "tags",
    "site",
    "value_or_url",
    "confidence",
    "status",
  ].join(",");
  const rows = results.map((r) =>
    [
      escapeCsvField(r.category ?? ""),
      escapeCsvField((r.tags ?? []).join("; ")),
      escapeCsvField(r.site),
      escapeCsvField(r.url),
      r.confidence !== undefined && r.confidence !== null
        ? `${r.confidence}%`
        : "",
      escapeCsvField(r.status),
    ].join(",")
  );
  return [header, ...rows].join("\n");
}

export function resultsToJson(
  meta: { target: string; toolName: string; exportedAt: string },
  results: ScanResult[]
): string {
  return JSON.stringify(
    {
      target: meta.target,
      tool: meta.toolName,
      exported_at: meta.exportedAt,
      count: results.length,
      results: results.map(
        ({ category, tags, site, url, confidence, status, metadata }) => {
          let parsedMeta: unknown = undefined;
          if (metadata) {
            try {
              parsedMeta = JSON.parse(metadata);
            } catch {
              parsedMeta = metadata;
            }
          }
          return {
            ...(category ? { category } : {}),
            ...(tags && tags.length > 0 ? { tags } : {}),
            site,
            url,
            ...(confidence !== undefined && confidence !== null
              ? { confidence }
              : {}),
            status,
            ...(parsedMeta !== undefined ? { metadata: parsedMeta } : {}),
          };
        }
      ),
    },
    null,
    2
  );
}

export async function exportResults(
  format: "json" | "csv",
  target: string,
  toolName: string,
  results: ScanResult[]
): Promise<boolean> {
  const safeTarget = target.replace(/[^a-zA-Z0-9_-]/g, "_") || "scan";
  const filename = `nimue-${toolName.toLowerCase()}-${safeTarget}.${format}`;
  const content =
    format === "json"
      ? resultsToJson(
          { target, toolName, exportedAt: new Date().toISOString() },
          results
        )
      : resultsToCsv(results);

  if (isTauriRuntime()) {
    const filePath = await save({
      defaultPath: filename,
      filters: [
        {
          name: format.toUpperCase(),
          extensions: [format],
        },
      ],
    });
    if (!filePath) return false;
    await writeTextFile(filePath, content);
    return true;
  }

  // Fallback for browser preview
  const blob = new Blob([content], {
    type: format === "json" ? "application/json" : "text/csv;charset=utf-8",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
  return true;
}
