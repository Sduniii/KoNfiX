import { FunctionBlock, GroupAddress, KnxDevice, Project, Room } from '../../types/knx'

export interface ProjectLookups {
  deviceById: Map<string, KnxDevice>
  channelOwnerById: Map<string, { device: KnxDevice; channel: KnxDevice['channels'][number] }>
  blockById: Map<string, FunctionBlock>
  gaById: Map<string, GroupAddress>
  gaByAddress: Map<string, GroupAddress>
  gaByOriginKey: Map<string, GroupAddress>
  roomById: Map<string, Room>
}

export function buildProjectLookups(project: Project): ProjectLookups {
  const deviceById = new Map<string, KnxDevice>()
  const channelOwnerById = new Map<string, { device: KnxDevice; channel: KnxDevice['channels'][number] }>()
  for (const d of project.devices) {
    deviceById.set(d.id, d)
    for (const ch of d.channels) {
      channelOwnerById.set(ch.id, { device: d, channel: ch })
    }
  }

  const blockById = new Map<string, FunctionBlock>()
  for (const b of project.blocks) {
    blockById.set(b.id, b)
  }

  const gaById = new Map<string, GroupAddress>()
  const gaByAddress = new Map<string, GroupAddress>()
  const gaByOriginKey = new Map<string, GroupAddress>()
  for (const g of project.group_addresses) {
    gaById.set(g.id, g)
    gaByAddress.set(g.address, g)
    if (g.origin_block_id && g.origin_pin_name) {
      gaByOriginKey.set(`${g.origin_block_id}:${g.origin_pin_name}`, g)
    }
  }

  const roomById = new Map(project.rooms.map((r) => [r.id, r]))

  return { deviceById, channelOwnerById, blockById, gaById, gaByAddress, gaByOriginKey, roomById }
}

export function resolveGaForConnection(
  conn: { from_node_id: string; from_pin: string; to_node_id: string; to_pin: string },
  lookups: ProjectLookups,
): GroupAddress | undefined {
  const { deviceById, blockById, gaById, gaByAddress, gaByOriginKey } = lookups
  const parseKo = (pin: string) => {
    if (pin.startsWith('ko-')) return parseInt(pin.replace('ko-', ''), 10)
    const n = parseInt(pin, 10)
    return isNaN(n) ? null : n
  }

  const resolveDeviceKoGa = (nodeId: string, koNum: number) => {
    const dev = deviceById.get(nodeId)
    if (!dev) return undefined
    const ko = dev.communication_objects?.find((k) => k.number === koNum)
    if (!ko) return undefined
    if (ko.group_addresses && ko.group_addresses.length > 0) {
      const ga = gaByAddress.get(ko.group_addresses[0])
      if (ga) return ga
    }
    if (ko.group_address_ids && ko.group_address_ids.length > 0) {
      const ga = gaById.get(ko.group_address_ids[0])
      if (ga) return ga
    }
    return undefined
  }

  const fromKoNum = parseKo(conn.from_pin)
  if (fromKoNum !== null) {
    const ga = resolveDeviceKoGa(conn.from_node_id, fromKoNum)
    if (ga) return ga
  }

  const toKoNum = parseKo(conn.to_pin)
  if (toKoNum !== null) {
    const ga = resolveDeviceKoGa(conn.to_node_id, toKoNum)
    if (ga) return ga
  }

  let ga = gaByOriginKey.get(`${conn.from_node_id}:${conn.from_pin}`)
  if (ga) return ga

  const targetBlock = blockById.get(conn.to_node_id)
  if (targetBlock) {
    if (conn.to_pin === 'up' || conn.to_pin === 'down') {
      ga = gaByOriginKey.get(`${targetBlock.id}:move`)
    } else if (conn.to_pin === 't' || conn.to_pin === 'p') {
      ga = gaByOriginKey.get(`${targetBlock.id}:sw`)
    } else if (conn.to_pin === 't_act') {
      ga = gaByOriginKey.get(`${targetBlock.id}:t_act`)
    } else if (conn.to_pin === 'trig') {
      ga =
        gaByOriginKey.get(`${targetBlock.id}:sw`) ||
        gaByOriginKey.get(`${targetBlock.id}:scene_ctrl`)
    } else {
      ga = gaByOriginKey.get(`${targetBlock.id}:${conn.to_pin}`)
    }
    if (ga) return ga

    const p = targetBlock.inputs.find((pin) => pin.id === conn.to_pin)
    if (p?.group_address_id) {
      ga = gaById.get(p.group_address_id)
      if (ga) return ga
    }
  }

  const sourceBlock = blockById.get(conn.from_node_id)
  if (sourceBlock) {
    const p = sourceBlock.outputs.find((pin) => pin.id === conn.from_pin)
    if (p?.group_address_id) {
      ga = gaById.get(p.group_address_id)
      if (ga) return ga
    }
  }

  return undefined
}

export function computePinSortYByDevice(
  project: Project,
  portalPositions: Record<string, { x: number; y: number }>,
  lookups: ProjectLookups,
): Map<string, Record<string, number>> {
  const nodeYMap = new Map<string, number>()
  project.blocks.forEach((b) => nodeYMap.set(b.id, b.position?.y ?? 0))
  project.devices.forEach((d) => {
    if (d.position) nodeYMap.set(d.id, d.position.y)
    d.channels.forEach((ch) => {
      if (ch.position) nodeYMap.set(ch.id, ch.position.y)
    })
  })
  Object.entries(portalPositions).forEach(([id, pos]) => nodeYMap.set(id, pos.y))

  const acc = new Map<string, Map<string, { sum: number; count: number }>>()
  const addHint = (devId: string, key: string, y: number) => {
    let inner = acc.get(devId)
    if (!inner) {
      inner = new Map()
      acc.set(devId, inner)
    }
    const prev = inner.get(key)
    if (prev) {
      prev.sum += y
      prev.count += 1
    } else {
      inner.set(key, { sum: y, count: 1 })
    }
  }

  const { deviceById } = lookups
  project.connections.forEach((conn) => {
    if (deviceById.has(conn.from_node_id)) {
      const y = nodeYMap.get(`portal-out-${conn.id}`) ?? nodeYMap.get(conn.to_node_id)
      if (y !== undefined) {
        addHint(conn.from_node_id, `out:${conn.from_pin}`, y)
      }
    }
    if (deviceById.has(conn.to_node_id)) {
      const y = nodeYMap.get(`portal-in-${conn.id}`) ?? nodeYMap.get(conn.from_node_id)
      if (y !== undefined) {
        addHint(conn.to_node_id, `in:${conn.to_pin}`, y)
      }
    }
  })

  const out = new Map<string, Record<string, number>>()
  acc.forEach((inner, devId) => {
    const rec: Record<string, number> = {}
    inner.forEach((v, k) => {
      rec[k] = v.sum / v.count
    })
    out.set(devId, rec)
  })
  return out
}
