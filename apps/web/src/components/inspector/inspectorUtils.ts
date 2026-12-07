import { DeviceChannel, GroupAddress, KnxDevice, Project } from '../../types/knx'

export interface SelectedChannelInfo {
  channel: DeviceChannel
  device: KnxDevice
}

export function findSelectedChannelInfo(
  project: Project | null,
  selectedBlockId: string | null,
): SelectedChannelInfo | null {
  if (!project || !selectedBlockId) return null
  for (const dev of project.devices) {
    const ch = dev.channels.find((c) => c.id === selectedBlockId)
    if (ch) return { channel: ch, device: dev }
  }
  return null
}

export function findChannelGroupAddress(
  project: Project | null,
  channelInfo: SelectedChannelInfo | null,
): GroupAddress | undefined {
  if (!project || !channelInfo) return undefined
  const { channel: ch, device: dev } = channelInfo
  const conn = project.connections.find(
    (c) =>
      c.from_node_id === ch.id ||
      c.to_node_id === ch.id ||
      (c.from_node_id === dev.id && (c.from_pin === `out-${ch.id}` || c.from_pin === 'out')) ||
      (c.to_node_id === dev.id && (c.to_pin === `in-${ch.id}` || c.to_pin === 'in')),
  )
  if (!conn) return undefined
  return project.group_addresses.find(
    (g) =>
      (g.origin_block_id === conn.from_node_id && g.origin_pin_name === conn.from_pin) ||
      g.origin_block_id === conn.to_node_id,
  )
}
