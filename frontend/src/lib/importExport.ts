// frontend/src/lib/importExport.ts
// Public facade re-exporting the focused import/export submodules.

export type { ExportFormat, ImportItem, ImportResult, ImportStatus, ImportStrategy } from './import-export/specs'
export { isImportSupported } from './import-export/specs'
export { exportItems } from './import-export/exportFormat'
export { parseImportedFile } from './import-export/parseFile'
export { classifyImportedItems, fetchVaultItems, runImport } from './import-export/importRunner'
