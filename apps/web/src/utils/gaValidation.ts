export type GaStyle = 'ThreeLevel' | 'TwoLevel' | 'Free'

export type GaParseResult =
  | {
      ok: true
      style: GaStyle
      address: string
      main: number
      middle: number
      sub: number
    }
  | {
      ok: false
      errorKey: 'format' | 'bounds'
    }

/**
 * Parses and validates ETS Group Addresses across ThreeLevel (`0..31/0..7/0..255`),
 * TwoLevel (`0..31/0..2047`), and Free (`1..65535`) styles while rejecting 0/0/0, 0/0, and 0.
 * Normalizes `main`, `middle`, `sub` and canonical `a/b/c` address (or preserves `TwoLevel`/`Free`
 * display if requested, defaulting to canonical 3-level string for backend compatibility).
 */
export function parseAndValidateGroupAddress(
  rawInput: string,
  allowedStyles: GaStyle[] = ['ThreeLevel', 'TwoLevel', 'Free']
): GaParseResult {
  const trimmed = rawInput.trim()
  if (!trimmed) {
    return { ok: false, errorKey: 'format' }
  }

  if (trimmed.includes('/')) {
    const parts = trimmed.split('/')
    if (parts.length === 3 && allowedStyles.includes('ThreeLevel')) {
      if (!parts.every((p) => /^\d+$/.test(p.trim()))) {
        return { ok: false, errorKey: 'format' }
      }
      const main = parseInt(parts[0], 10)
      const middle = parseInt(parts[1], 10)
      const sub = parseInt(parts[2], 10)
      if (
        main < 0 ||
        main > 31 ||
        middle < 0 ||
        middle > 7 ||
        sub < 0 ||
        sub > 255 ||
        (main === 0 && middle === 0 && sub === 0)
      ) {
        return { ok: false, errorKey: 'bounds' }
      }
      return {
        ok: true,
        style: 'ThreeLevel',
        address: `${main}/${middle}/${sub}`,
        main,
        middle,
        sub,
      }
    }

    if (parts.length === 2 && allowedStyles.includes('TwoLevel')) {
      if (!parts.every((p) => /^\d+$/.test(p.trim()))) {
        return { ok: false, errorKey: 'format' }
      }
      const main = parseInt(parts[0], 10)
      const twoLevelSub = parseInt(parts[1], 10)
      if (
        main < 0 ||
        main > 31 ||
        twoLevelSub < 0 ||
        twoLevelSub > 2047 ||
        (main === 0 && twoLevelSub === 0)
      ) {
        return { ok: false, errorKey: 'bounds' }
      }
      const middle = (twoLevelSub >> 8) & 0x07
      const sub = twoLevelSub & 0xff
      return {
        ok: true,
        style: 'TwoLevel',
        address: `${main}/${middle}/${sub}`,
        main,
        middle,
        sub,
      }
    }

    return { ok: false, errorKey: 'format' }
  }

  if (/^\d+$/.test(trimmed) && allowedStyles.includes('Free')) {
    const raw16 = parseInt(trimmed, 10)
    if (raw16 < 1 || raw16 > 65535) {
      return { ok: false, errorKey: 'bounds' }
    }
    const main = (raw16 >> 11) & 0x1f
    const middle = (raw16 >> 8) & 0x07
    const sub = raw16 & 0xff
    return {
      ok: true,
      style: 'Free',
      address: `${main}/${middle}/${sub}`,
      main,
      middle,
      sub,
    }
  }

  return { ok: false, errorKey: 'format' }
}
