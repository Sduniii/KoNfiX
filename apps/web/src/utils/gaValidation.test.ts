import { describe, expect, test } from 'bun:test'
import { parseAndValidateGroupAddress } from './gaValidation'

describe('gaValidation', () => {
  test('parses valid ThreeLevel group addresses and rejects 0/0/0 or out-of-bounds', () => {
    expect(parseAndValidateGroupAddress('1/2/3')).toEqual({
      ok: true,
      style: 'ThreeLevel',
      address: '1/2/3',
      main: 1,
      middle: 2,
      sub: 3,
    })
    expect(parseAndValidateGroupAddress('31/7/255')).toEqual({
      ok: true,
      style: 'ThreeLevel',
      address: '31/7/255',
      main: 31,
      middle: 7,
      sub: 255,
    })
    expect(parseAndValidateGroupAddress('0/0/0')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('32/0/1')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('1/8/0')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('1/0/256')).toEqual({ ok: false, errorKey: 'bounds' })
  })

  test('parses valid TwoLevel group addresses and maps to canonical 3-level values', () => {
    // 1/300 -> main=1, middle=(300>>8)=1, sub=(300&0xff)=44
    expect(parseAndValidateGroupAddress('1/300')).toEqual({
      ok: true,
      style: 'TwoLevel',
      address: '1/1/44',
      main: 1,
      middle: 1,
      sub: 44,
    })
    expect(parseAndValidateGroupAddress('0/0')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('1/2048')).toEqual({ ok: false, errorKey: 'bounds' })
  })

  test('parses valid Free group addresses (1..65535) and rejects 0 or >65535', () => {
    // 2305 = (1 << 11) | (1 << 8) | 1 => 1/1/1
    expect(parseAndValidateGroupAddress('2305')).toEqual({
      ok: true,
      style: 'Free',
      address: '1/1/1',
      main: 1,
      middle: 1,
      sub: 1,
    })
    expect(parseAndValidateGroupAddress('0')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('65536')).toEqual({ ok: false, errorKey: 'bounds' })
    expect(parseAndValidateGroupAddress('abc')).toEqual({ ok: false, errorKey: 'format' })
  })
})
