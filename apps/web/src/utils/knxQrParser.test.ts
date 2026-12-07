// @ts-expect-error -- bun:test types are provided by the Bun test runner
import { describe, expect, it } from 'bun:test'
import {
  formatFdsk,
  formatSerialNumber,
  parseKnxCertificateQr,
} from './knxQrParser'

describe('knxQrParser', () => {
  it('formats 12-hex serial numbers into colon-separated uppercase form', () => {
    expect(formatSerialNumber('00837b400285')).toBe('00:83:7B:40:02:85')
    expect(formatSerialNumber('00-83-7B-40-02-85')).toBe('00:83:7B:40:02:85')
    expect(formatSerialNumber('INVALID')).toBe('INVALID')
  })

  it('preserves both 32-hex FDSKs and 30-alnum hyphenated KNX FDSKs', () => {
    expect(formatFdsk('a1b2c3d4-e5f6-0718-293a-4b5c6d7e8f90')).toBe(
      'A1B2C3D4E5F60718293A4B5C6D7E8F90'
    )
    expect(formatFdsk('01234-56789-abcde-fghij-klmno-pqrst')).toBe(
      '01234-56789-ABCDE-FGHIJ-KLMNO-PQRST'
    )
    expect(formatFdsk('0123456789ABCDEFGHIJKLMNOPQRST')).toBe(
      '01234-56789-ABCDE-FGHIJ-KLMNO-PQRST'
    )
  })

  it('parses official KNX:S:...;F:...;P:... QR strings with alphanumeric FDSK and part number', () => {
    const res = parseKnxCertificateQr(
      'KNX:S:00837B400285;F:01234-56789-ABCDE-FGHIJ-KLMNO-PQRST;P:MTN6705-0008'
    )
    expect(res.valid).toBe(true)
    expect(res.serialNumber).toBe('00:83:7B:40:02:85')
    expect(res.fdsk).toBe('01234-56789-ABCDE-FGHIJ-KLMNO-PQRST')
    expect(res.partNumber).toBe('MTN6705-0008')
  })

  it('parses official KNX: QR strings with 32-hex FDSK and extracts P: cleanly', () => {
    const res = parseKnxCertificateQr(
      'KNX:S:00837B400285;F:0123456789ABCDEF0123456789ABCDEF;P:5WG1212-1AB11'
    )
    expect(res.valid).toBe(true)
    expect(res.serialNumber).toBe('00:83:7B:40:02:85')
    expect(res.fdsk).toBe('0123456789ABCDEF0123456789ABCDEF')
    expect(res.partNumber).toBe('5WG1212-1AB11')
  })

  it('does not corrupt serial or synthesize FDSK from P: when F: is omitted', () => {
    const res = parseKnxCertificateQr(
      'KNX:S:00837B400285;P:AABBCCDDEEFF00112233445566778899'
    )
    expect(res.valid).toBe(true)
    expect(res.serialNumber).toBe('00:83:7B:40:02:85')
    expect(res.fdsk).toBeUndefined()
    expect(res.partNumber).toBe('AABBCCDDEEFF00112233445566778899')
  })

  it('parses short S:...;F:...;P:... strings without KNX: prefix', () => {
    const res = parseKnxCertificateQr(
      'S:00:83:7B:40:02:85;F:01234-56789-ABCDE-FGHIJ-KLMNO-PQRST;P:MDT-AKD'
    )
    expect(res.valid).toBe(true)
    expect(res.serialNumber).toBe('00:83:7B:40:02:85')
    expect(res.fdsk).toBe('01234-56789-ABCDE-FGHIJ-KLMNO-PQRST')
    expect(res.partNumber).toBe('MDT-AKD')
  })

  it('parses raw and delimited FDSK / Serial+FDSK formats', () => {
    const rawAlnum = parseKnxCertificateQr('01234-56789-ABCDE-FGHIJ-KLMNO-PQRST')
    expect(rawAlnum.valid).toBe(true)
    expect(rawAlnum.fdsk).toBe('01234-56789-ABCDE-FGHIJ-KLMNO-PQRST')

    const delimited = parseKnxCertificateQr(
      '00837B400285-01234-56789-ABCDE-FGHIJ-KLMNO-PQRST'
    )
    expect(delimited.valid).toBe(true)
    expect(delimited.serialNumber).toBe('00:83:7B:40:02:85')
    expect(delimited.fdsk).toBe('01234-56789-ABCDE-FGHIJ-KLMNO-PQRST')

    const packed44 = parseKnxCertificateQr(
      '00837B4002850123456789ABCDEF0123456789ABCDEF'
    )
    expect(packed44.valid).toBe(true)
    expect(packed44.serialNumber).toBe('00:83:7B:40:02:85')
    expect(packed44.fdsk).toBe('0123456789ABCDEF0123456789ABCDEF')
  })

  it('rejects empty or invalid certificate payloads', () => {
    expect(parseKnxCertificateQr('').valid).toBe(false)
    expect(parseKnxCertificateQr('   ').valid).toBe(false)
    expect(parseKnxCertificateQr('NOT-A-KNX-CERT').valid).toBe(false)
    expect(parseKnxCertificateQr('KNX:S:SHORT;F:TOO_SHORT;P:X').valid).toBe(false)
  })

  it('rejects malformed F: even when S: is valid and rejects illegal FDSK characters', () => {
    const malformedF = parseKnxCertificateQr(
      'KNX:S:00837B400285;F:TOO_SHORT;P:MTN6705-0008'
    )
    expect(malformedF.valid).toBe(false)
    expect(malformedF.fdsk).toBeUndefined()

    const nonHex32 = parseKnxCertificateQr(
      'KNX:S:00837B400285;F:0123456789ABCDEF0123456789ABCDEG;P:MTN6705-0008'
    )
    expect(nonHex32.valid).toBe(false)
    expect(nonHex32.fdsk).toBeUndefined()

    expect(
      parseKnxCertificateQr('01234$56789-ABCDE-FGHIJ-KLMNO-PQRST').valid
    ).toBe(false)
  })
})
