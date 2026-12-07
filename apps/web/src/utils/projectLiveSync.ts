import { GroupAddress, KnxDevice, KnxTelegram, Project } from '../types/knx'
import { DeviceKoLinksDelta } from '../services/api'
import { enqueueBlockStatePatch, getLiveBlockStateSnapshot } from '../services/liveBusStore'

/**
 * Optimistically removes blocks, their connected wires, and their auto-generated
 * group addresses (`!ga.is_custom && ga.origin_block_id`) without touching `prev.devices`.
 */
export function removeBlocksOptimistically(
  prev: Project,
  blockIds: string[],
): Project {
  if (blockIds.length === 0) return prev
  const idSet = new Set(blockIds)
  return {
    ...prev,
    blocks: prev.blocks.filter((b) => !idSet.has(b.id)),
    connections: prev.connections.filter(
      (c) => !idSet.has(c.from_node_id) && !idSet.has(c.to_node_id),
    ),
    group_addresses: prev.group_addresses.filter(
      (ga) => ga.is_custom || !ga.origin_block_id || !idSet.has(ga.origin_block_id),
    ),
  }
}

/**
 * Merges a server slim delta of device KO links into the existing device list
 * without cloning devices or communication objects that did not change.
 */
export function applyDeviceKoLinks(
  devices: KnxDevice[],
  links?: DeviceKoLinksDelta[],
): KnxDevice[] {
  if (!links) return devices
  const byDevice = new Map<string, Map<number, DeviceKoLinksDelta>>()
  for (const link of links) {
    let inner = byDevice.get(link.device_id)
    if (!inner) {
      inner = new Map()
      byDevice.set(link.device_id, inner)
    }
    inner.set(link.ko_number, link)
  }

  let anyDeviceChanged = false
  const nextDevices = devices.map((dev) => {
    if (!dev.communication_objects) return dev
    const devLinks = byDevice.get(dev.id)
    let koChanged = false
    const nextKos = dev.communication_objects.map((ko) => {
      const link = devLinks?.get(ko.number)
      const nextAddrs = link ? link.group_addresses : []
      const nextIds = link ? link.group_address_ids : []
      const sameAddrs =
        (ko.group_addresses?.length ?? 0) === nextAddrs.length &&
        nextAddrs.every((a, idx) => ko.group_addresses[idx] === a)
      const sameIds =
        (ko.group_address_ids?.length ?? 0) === nextIds.length &&
        nextIds.every((id, idx) => ko.group_address_ids[idx] === id)
      if (sameAddrs && sameIds) return ko
      koChanged = true
      return { ...ko, group_addresses: nextAddrs, group_address_ids: nextIds }
    })
    if (!koChanged) return dev
    anyDeviceChanged = true
    return { ...dev, communication_objects: nextKos }
  })
  return anyDeviceChanged ? nextDevices : devices
}

/**
 * Applies a live KNX bus telegram to matching FunctionBlocks via `liveBusStore`
 * without triggering a full React project state rebuild.
 */
export function syncLiveBlocksFromTelegram(
  latest: KnxTelegram | null | undefined,
  gaByAddress: Map<string, GroupAddress>,
  currentProject: Project | null,
): void {
  if (!latest || !latest.destination || !currentProject) return
  const ga = gaByAddress.get(latest.destination)
  if (!ga) return

  const valStr = latest.value_formatted.toLowerCase().trim()
  const numVal = parseFloat(valStr)
  const isNumeric = !isNaN(numVal)

  for (const block of currentProject.blocks) {
    const hasMatchingInput = block.inputs.some((p) => p.group_address_id === ga.id)
    const hasMatchingOutput = block.outputs.some((p) => p.group_address_id === ga.id)
    if (!hasMatchingInput && !hasMatchingOutput) continue

    const curState = getLiveBlockStateSnapshot(block.id) ?? block.state ?? {}

    if (block.block_type === 'BlindController') {
      if (
        valStr.includes('%') ||
        (isNumeric && numVal >= 0 && numVal <= 100 && !valStr.includes('c'))
      ) {
        if (curState.position !== numVal) {
          enqueueBlockStatePatch(block.id, { position: numVal, current_position: numVal })
        }
      } else if (
        valStr === '1' ||
        valStr === 'true' ||
        valStr === 'ein' ||
        valStr.includes('ab') ||
        valStr.includes('auf')
      ) {
        const isDown = ga.name.toLowerCase().includes('ab')
        const dir = isDown ? 'down' : 'up'
        if (curState.is_moving !== true || curState.direction !== dir) {
          enqueueBlockStatePatch(block.id, { is_moving: true, direction: dir })
        }
      } else if (
        valStr === '0' ||
        valStr === 'false' ||
        valStr === 'aus' ||
        valStr.includes('stopp')
      ) {
        if (curState.is_moving !== false) {
          enqueueBlockStatePatch(block.id, { is_moving: false })
        }
      }
    } else if (block.block_type === 'LightController') {
      if (valStr === '1' || valStr === 'true' || valStr === 'ein' || valStr === 'on') {
        if (curState.is_on !== true) {
          enqueueBlockStatePatch(block.id, { is_on: true, brightness: curState.brightness || 100 })
        }
      } else if (valStr === '0' || valStr === 'false' || valStr === 'aus' || valStr === 'off') {
        if (curState.is_on !== false) {
          enqueueBlockStatePatch(block.id, { is_on: false })
        }
      } else if (isNumeric) {
        const targetOn = numVal > 0
        if (curState.brightness !== numVal || curState.is_on !== targetOn) {
          enqueueBlockStatePatch(block.id, { is_on: targetOn, brightness: numVal })
        }
      }
    } else if (block.block_type === 'ClimateController') {
      if (isNumeric && curState.current_temp !== numVal) {
        enqueueBlockStatePatch(block.id, { current_temp: numVal, act_temp: numVal })
      }
    }
  }
}
