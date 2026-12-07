import { describe, expect, test } from 'bun:test'
import {
  clearLiveBusStore,
  enqueueBlockStatePatch,
  enqueueGaTelegram,
  flushPendingLiveUpdates,
  getLiveBlockStateSnapshot,
  getLiveGaTelegramSnapshot,
  setLiveBlockStateImmediate,
  subscribeBlockState,
} from './liveBusStore'

describe('liveBusStore', () => {
  test('selectively notifies only subscribers of updated blocks after batch flush', () => {
    clearLiveBusStore()

    let block1Calls = 0
    let block2Calls = 0
    const unsub1 = subscribeBlockState('b1', () => {
      block1Calls += 1
    })
    const unsub2 = subscribeBlockState('b2', () => {
      block2Calls += 1
    })

    enqueueBlockStatePatch('b1', { is_on: true })
    enqueueBlockStatePatch('b1', { brightness: 75 })
    flushPendingLiveUpdates()

    expect(block1Calls).toBe(1)
    expect(block2Calls).toBe(0)
    expect(getLiveBlockStateSnapshot('b1')).toEqual({ is_on: true, brightness: 75 })

    setLiveBlockStateImmediate('b2', { position: 50 })
    expect(block2Calls).toBe(1)
    expect(getLiveBlockStateSnapshot('b2')).toEqual({ position: 50 })

    enqueueGaTelegram({
      id: 't1',
      timestamp: '12:00:00',
      source: '1.1.1',
      destination: '1/1/10',
      dpt: '1.001',
      value_raw: [1],
      value_formatted: 'EIN (1)',
      telegram_type: 'Write',
    })
    flushPendingLiveUpdates()
    expect(getLiveGaTelegramSnapshot('1/1/10')?.value_formatted).toBe('EIN (1)')

    unsub1()
    unsub2()
    clearLiveBusStore()
  })
})
