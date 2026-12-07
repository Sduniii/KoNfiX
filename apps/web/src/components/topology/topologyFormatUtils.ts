import { FilterTableSummary } from '../../types/topology'

export function hexBitmapToBytes(hex: string): Uint8Array<ArrayBuffer> {
  const buffer = new ArrayBuffer(Math.floor(hex.length / 2))
  const bytes = new Uint8Array(buffer)
  for (let i = 0; i + 1 < hex.length; i += 2) {
    bytes[i / 2] = parseInt(hex.substring(i, i + 2), 16)
  }
  return bytes
}

export function triggerFilterBinaryDownload(filterTable: FilterTableSummary | null): void {
  if (!filterTable || !filterTable.raw_bitmap_hex) return
  const bytes = hexBitmapToBytes(filterTable.raw_bitmap_hex)
  const blob = new Blob([bytes], { type: 'application/octet-stream' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `filtertabelle_linie_${filterTable.line_address.replace('.', '_')}.bin`
  document.body.appendChild(a)
  a.click()
  document.body.removeChild(a)
  URL.revokeObjectURL(url)
}
