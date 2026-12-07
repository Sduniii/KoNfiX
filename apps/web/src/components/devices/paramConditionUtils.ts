import { CommunicationObject, DeviceParameter, KnxDevice } from '../../types/knx'

export interface ParamConditionStatus {
  isActive: boolean
  ctrlParam?: DeviceParameter
  ctrlParamName: string
  requiredValuesText: string
  targetPage?: string
  targetParamId?: string
}

export interface ParamSubPageNode {
  name: string
  fullPath: string
  count: number
  visibleCount: number
}

export interface ParamPageNode {
  name: string
  fullPath: string
  children: ParamSubPageNode[]
  count: number
  visibleCount: number
}

export function buildParamLookupMaps(params: DeviceParameter[]): {
  paramById: Map<string, DeviceParameter>
  paramByName: Map<string, DeviceParameter>
} {
  const paramById = new Map<string, DeviceParameter>()
  const paramByName = new Map<string, DeviceParameter>()
  for (const p of params) {
    paramById.set(p.id, p)
    if (!paramByName.has(p.name)) {
      paramByName.set(p.name, p)
    }
  }
  return { paramById, paramByName }
}

export function findParamByRef(
  params: DeviceParameter[],
  paramById: Map<string, DeviceParameter>,
  paramByName: Map<string, DeviceParameter>,
  refId: string,
): DeviceParameter | undefined {
  return (
    paramById.get(refId) ??
    paramByName.get(refId) ??
    params.find((p) => p.id.endsWith(refId))
  )
}

export function evaluateParamConditionStatus(
  p: DeviceParameter,
  paramById: Map<string, DeviceParameter>,
  paramEdits: Record<string, string>,
  ctrlParamFallbackLabel: string,
): ParamConditionStatus {
  if (!p.depends_on) {
    return { isActive: true, ctrlParamName: '', requiredValuesText: '' }
  }

  const conditions =
    p.depends_on.conditions && p.depends_on.conditions.length > 0
      ? p.depends_on.conditions
      : [{ param_id: p.depends_on.param_id, when_values: p.depends_on.when_values }]

  for (const cond of conditions) {
    const ctrlParam = paramById.get(cond.param_id)
    const currentVal =
      paramEdits[cond.param_id] !== undefined
        ? paramEdits[cond.param_id]
        : ctrlParam?.value ?? ''

    const isMatch = Array.isArray(cond.when_values) && cond.when_values.includes(currentVal)
    if (!isMatch) {
      let reqText = ''
      if (ctrlParam) {
        const matchedOptions = (ctrlParam.enum_options || [])
          .filter((o) => cond.when_values.includes(o.value))
          .map((o) => `"${o.text}"`)
        if (matchedOptions.length > 0) {
          reqText = matchedOptions.join(' oder ')
        } else if (cond.when_values.length > 0) {
          reqText = cond.when_values.map((v) => `"${v}"`).join(' / ')
        }
      } else {
        reqText = cond.when_values.map((v) => `"${v}"`).join(' / ')
      }

      const ctrlName = ctrlParam?.text || ctrlParam?.name || ctrlParamFallbackLabel
      return {
        isActive: false,
        ctrlParam,
        ctrlParamName: ctrlName,
        requiredValuesText: reqText,
        targetPage: ctrlParam?.page || undefined,
        targetParamId: ctrlParam?.id || undefined,
      }
    }
  }

  return { isActive: true, ctrlParamName: '', requiredValuesText: '' }
}

export function evaluateKoActive(
  ko: CommunicationObject,
  device: KnxDevice | null,
  paramById: Map<string, DeviceParameter>,
  paramByName: Map<string, DeviceParameter>,
  paramEdits: Record<string, string>,
): boolean {
  if (!ko.depends_on) {
    if (device?.visible_ko_numbers && device.visible_ko_numbers.length > 0) {
      return device.visible_ko_numbers.includes(ko.number)
    }
    return true
  }

  const conditions =
    ko.depends_on.conditions && ko.depends_on.conditions.length > 0
      ? ko.depends_on.conditions
      : [{ param_id: ko.depends_on.param_id, when_values: ko.depends_on.when_values }]

  for (const cond of conditions) {
    const ctrlParam = paramById.get(cond.param_id) ?? paramByName.get(cond.param_id)
    const currentVal =
      paramEdits[cond.param_id] !== undefined
        ? paramEdits[cond.param_id]
        : ctrlParam?.value ?? ''

    const isMatch = Array.isArray(cond.when_values) && cond.when_values.includes(currentVal)
    if (!isMatch) {
      return false
    }
  }
  return true
}

export function evaluateParamVisible(
  p: DeviceParameter,
  paramById: Map<string, DeviceParameter>,
  paramEdits: Record<string, string>,
  ctrlParamFallbackLabel: string,
): boolean {
  if (p.access === 'None') return false
  const nameLower = p.name.toLowerCase()
  const textLower = (p.text || '').toLowerCase()
  if (nameLower.startsWith('dummy') || textLower.startsWith('dummy')) return false
  if (
    !p.text ||
    ((p.text === p.name || textLower.replace(/ /g, '_') === nameLower) &&
      (p.name.includes('_') ||
        p.name.startsWith('logic_') ||
        p.name.startsWith('SetInvisible') ||
        p.name.startsWith('GlobalSwitch') ||
        p.name.startsWith('OM_') ||
        p.name.startsWith('HWT')))
  ) {
    return false
  }
  return evaluateParamConditionStatus(p, paramById, paramEdits, ctrlParamFallbackLabel).isActive
}

export function buildParamPageTree(
  params: DeviceParameter[],
  isVisible: (p: DeviceParameter) => boolean,
  showAllParams: boolean,
): ParamPageNode[] {
  const map = new Map<
    string,
    {
      name: string
      fullPath: string
      children: Map<string, ParamSubPageNode>
      count: number
      visibleCount: number
    }
  >()

  params.forEach((p) => {
    const pageList = p.pages && p.pages.length > 0 ? p.pages : p.page ? [p.page] : []
    pageList.forEach((rawPage) => {
      const parts = rawPage.split(' > ')
      const rootName = parts[0]
      const subName = parts.length > 1 ? parts.slice(1).join(' > ') : undefined

      if (!map.has(rootName)) {
        map.set(rootName, {
          name: rootName,
          fullPath: rootName,
          children: new Map(),
          count: 0,
          visibleCount: 0,
        })
      }

      const root = map.get(rootName)!
      const visible = isVisible(p)

      root.count++
      if (visible) root.visibleCount++

      if (subName) {
        if (!root.children.has(subName)) {
          root.children.set(subName, {
            name: subName,
            fullPath: rawPage,
            count: 0,
            visibleCount: 0,
          })
        }
        const sub = root.children.get(subName)!
        sub.count++
        if (visible) sub.visibleCount++
      }
    })
  })

  return Array.from(map.values())
    .filter((r) => showAllParams || r.visibleCount > 0)
    .map((r) => ({
      ...r,
      children: Array.from(r.children.values()).filter((c) => showAllParams || c.visibleCount > 0),
    }))
}
