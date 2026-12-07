import jsQR from 'jsqr'

export interface KnxCertificateQrResult {
  serialNumber?: string
  fdsk?: string
  partNumber?: string
  rawText: string
  valid: boolean
}

/**
 * Normalizes a 12-char hex serial into standard MAC/KNX colon format (e.g. 00:83:7B:40:02:85)
 */
export function formatSerialNumber(raw: string): string {
  const clean = raw.replace(/[^0-9a-fA-F]/g, '').toUpperCase()
  if (clean.length === 12) {
    return clean.match(/.{2}/g)?.join(':') || raw
  }
  return raw
}

/**
 * Normalizes an FDSK into either:
 * - 32 uppercase hex characters (e.g. "0123456789ABCDEF0123456789ABCDEF")
 * - 30 uppercase alphanumeric chars formatted in 6 hyphenated 5-char blocks
 *   (e.g. "01234-56789-ABCDE-FGHIJ-KLMNO-PQRST", matching KNX TP Data Secure FDSK)
 * Illegal characters outside [0-9a-zA-Z\s-] are preserved rather than stripped.
 */
export function formatFdsk(raw: string): string {
  if (/[^0-9a-zA-Z\s-]/.test(raw)) {
    return raw.trim().toUpperCase()
  }
  const cleaned = raw.replace(/[\s-]/g, '').toUpperCase()
  if (/^[0-9A-F]{32}$/.test(cleaned)) {
    return cleaned
  }
  if (/^[0-9A-Z]{30}$/.test(cleaned)) {
    return cleaned.match(/.{5}/g)?.join('-') || cleaned
  }
  return cleaned
}

export function isValidFdsk(fdsk?: string): boolean {
  if (!fdsk) return false
  return /^[0-9A-F]{32}$/.test(fdsk) || /^[0-9A-Z]{5}(-[0-9A-Z]{5}){5}$/.test(fdsk)
}

function isValidSerial(serial?: string): boolean {
  if (!serial) return false
  return serial.replace(/[^0-9a-fA-F]/g, '').length === 12
}

/**
 * Parses official KNX QR-Code strings or custom certificate formats
 * Official standard: KNX:S:<SerialNumber>;F:<FDSK>[;P:<PartNumber>...]
 */
export function parseKnxCertificateQr(rawText: string): KnxCertificateQrResult {
  const text = rawText.trim()
  if (!text) {
    return { rawText, valid: false }
  }

  let serialNumber: string | undefined
  let fdsk: string | undefined
  let partNumber: string | undefined
  let matchedStructured = false
  let hasInvalidField = false

  const applyKvParts = (parts: string[]) => {
    for (const part of parts) {
      const idx = part.indexOf(':')
      if (idx === -1) continue
      const key = part.substring(0, idx).trim().toUpperCase()
      const val = part.substring(idx + 1).trim()
      if (key === 'S') {
        const formatted = val ? formatSerialNumber(val) : ''
        if (val && !/[^0-9a-fA-F:\s-]/.test(val) && isValidSerial(formatted)) {
          serialNumber = formatted
        } else {
          serialNumber = undefined
          hasInvalidField = true
        }
      } else if (key === 'F') {
        const formatted = val ? formatFdsk(val) : ''
        if (val && isValidFdsk(formatted)) {
          fdsk = formatted
        } else {
          fdsk = undefined
          hasInvalidField = true
        }
      } else if (key === 'P' && val) {
        partNumber = val
      }
    }
  }

  // 1. Official KNX scheme: KNX:S:...;F:...;P:...
  if (text.toUpperCase().startsWith('KNX:')) {
    matchedStructured = true
    applyKvParts(text.substring(4).split(';'))
  }

  // 2. Short key-value scheme: S:...;F:...;P:... (without KNX: prefix)
  if (!matchedStructured && /(?:^|;)(?:S|F|P):/i.test(text)) {
    matchedStructured = true
    applyKvParts(text.split(';'))
  }

  // 3. Delimited raw string fallback: e.g. <serial>-<fdsk> (supports 32-hex or 30-alnum hyphenated FDSK)
  if (!matchedStructured && !serialNumber && !fdsk) {
    const sepIdx = text.search(/[-–_]/)
    if (sepIdx > 0) {
      const head = text.slice(0, sepIdx)
      const tail = text.slice(sepIdx + 1)
      const headHex = head.replace(/[^0-9a-fA-F]/g, '')
      const formattedTail = formatFdsk(tail)
      if (!/[^0-9a-fA-F:]/.test(head) && headHex.length === 12 && isValidFdsk(formattedTail)) {
        serialNumber = formatSerialNumber(headHex)
        fdsk = formattedTail
      }
    }
  }

  // 4. Raw FDSK or Serial+FDSK fallback (only if no structured prefix matched and no illegal symbols)
  if (!matchedStructured && !fdsk && !serialNumber && !/[^0-9a-zA-Z\s-]/.test(text)) {
    const alnumOnly = text.replace(/[\s-]/g, '').toUpperCase()
    if (/^[0-9A-F]{32}$/.test(alnumOnly)) {
      fdsk = alnumOnly
    } else if (/^[0-9A-Z]{30}$/.test(alnumOnly)) {
      fdsk = formatFdsk(alnumOnly)
    } else if (/^[0-9A-F]{44}$/.test(alnumOnly) && (alnumOnly.startsWith('00') || alnumOnly.startsWith('01'))) {
      serialNumber = formatSerialNumber(alnumOnly.slice(0, 12))
      fdsk = alnumOnly.slice(12)
    }
  }

  const valid = !hasInvalidField && (isValidFdsk(fdsk) || isValidSerial(serialNumber))

  return {
    serialNumber,
    fdsk,
    partNumber,
    rawText,
    valid,
  }
}

/**
 * Decodes a QR code from an HTML Video element or Canvas context using BarcodeDetector or jsQR
 */
export async function decodeQrFromImageData(
  imageData: ImageData
): Promise<string | null> {
  // Fallback / standard decoder: jsQR
  const code = jsQR(imageData.data, imageData.width, imageData.height, {
    inversionAttempts: 'dontInvert',
  })
  if (code && code.data) {
    return code.data
  }

  // Second pass with inverted colors for high-contrast inverted stickers
  const inverted = jsQR(imageData.data, imageData.width, imageData.height, {
    inversionAttempts: 'onlyInvert',
  })
  if (inverted && inverted.data) {
    return inverted.data
  }

  return null
}
