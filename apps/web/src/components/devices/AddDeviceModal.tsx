import React, { useState, useMemo, useEffect, useRef, useCallback } from 'react'
import {
  X,
  Search,
  Cpu,
  Plus,
  Trash2,
  Sliders,
  Building,
  Sparkles,
  Upload,
  AlertCircle,
  Loader2,
  Database,
  RefreshCw,
  DownloadCloud,
  Globe,
} from 'lucide-react'
import {
  KnxDevice,
  Room,
  ChannelType,
  DeviceChannel,
  CatalogProduct,
  CatalogProductSummary,
  OnlineCatalogDevice,
} from '../../types/knx'
import {
  HARDWARE_CATALOG,
  CatalogDeviceTemplate,
  createDeviceFromTemplate,
  getNextIndividualAddress,
} from '../../data/hardwareCatalog'
import {
  fetchCatalogProducts,
  fetchCatalogProduct,
  importKnxprodFile,
  importYamlFile,
  searchOnlineCatalog,
  importOnlineDevice,
  createDeviceFromProduct,
  downloadDefaultCatalog,
  syncProjectWithCatalog,
} from '../../services/api'
import { useTranslation } from '../../i18n'
import { useDialog } from '../ui/dialogContext'

interface AddDeviceModalProps {
  isOpen: boolean
  onClose: () => void
  existingDevices: KnxDevice[]
  rooms: Room[]
  currentRoomId: string | null
  onAddDevice: (device: KnxDevice) => void
}

export const AddDeviceModal: React.FC<AddDeviceModalProps> = ({
  isOpen,
  onClose,
  existingDevices,
  rooms,
  currentRoomId,
  onAddDevice,
}) => {
  const { t } = useTranslation()
  const dialog = useDialog()
  const [tab, setTab] = useState<'knxprod' | 'templates' | 'custom'>('knxprod')

  // .knxprod Catalog State
  const [knxprodProducts, setKnxprodProducts] = useState<CatalogProductSummary[]>([])
  const [selectedSummary, setSelectedSummary] = useState<CatalogProductSummary | null>(null)
  const [selectedProduct, setSelectedProduct] = useState<CatalogProduct | null>(null)
  const [isLoadingProductDetail, setIsLoadingProductDetail] = useState<boolean>(false)
  const [isLoadingCatalog, setIsLoadingCatalog] = useState<boolean>(false)
  const [, setCatalogError] = useState<string | null>(null)
  const [knxprodSearch, setKnxprodSearch] = useState('')
  const [selectedKnxprodManufacturer, setSelectedKnxprodManufacturer] = useState<string>('all')
  const [previewSubTab, setPreviewSubTab] = useState<'kos' | 'params'>('kos')
  const [isUploading, setIsUploading] = useState(false)
  const [isDownloadingDefault, setIsDownloadingDefault] = useState(false)
  const [isSyncingProject, setIsSyncingProject] = useState(false)
  const [syncStatusMessage, setSyncStatusMessage] = useState<string | null>(null)
  const fileInputRef = useRef<HTMLInputElement | null>(null)

  // Online Catalog State (db.konfix.sduni.de)
  const [catalogMode, setCatalogMode] = useState<'local' | 'online'>('local')
  const [onlineProducts, setOnlineProducts] = useState<OnlineCatalogDevice[]>([])
  const [isLoadingOnline, setIsLoadingOnline] = useState<boolean>(false)
  const [onlineError, setOnlineError] = useState<string | null>(null)
  const [isImportingOnline, setIsImportingOnline] = useState<string | null>(null)

  const onlineSearchSeqRef = useRef(0)
  const productDetailSeqRef = useRef(0)
  const wasOpenRef = useRef(false)

  const handleSearchOnline = useCallback(async (queryText: string) => {
    const reqSeq = ++onlineSearchSeqRef.current
    setIsLoadingOnline(true)
    setOnlineError(null)
    try {
      const res = await searchOnlineCatalog(queryText)
      if (reqSeq !== onlineSearchSeqRef.current) return
      setOnlineProducts(res.devices || [])
    } catch (err: any) {
      if (reqSeq !== onlineSearchSeqRef.current) return
      console.warn('Online catalog search error:', err)
      setOnlineError(err.message || 'Online-Katalog konnte nicht abgefragt werden.')
    } finally {
      if (reqSeq === onlineSearchSeqRef.current) {
        setIsLoadingOnline(false)
      }
    }
  }, [])

  const [lastImportedProductId, setLastImportedProductId] = useState<string | null>(null)

  const handleImportOnlineDevice = async (device: OnlineCatalogDevice) => {
    setIsImportingOnline(device.order_number)
    setCatalogError(null)
    try {
      const importedProduct = await importOnlineDevice(device.order_number)
      await loadKnxprodCatalog()
      setLastImportedProductId(importedProduct.id)
      setSelectedSummary({
        id: importedProduct.id,
        order_number: importedProduct.order_number,
        manufacturer: importedProduct.manufacturer,
        name: importedProduct.name,
        hardware_name: importedProduct.hardware_name,
        application_program: importedProduct.application_program,
        mask_version: importedProduct.mask_version,
        bus_current_ma: importedProduct.bus_current_ma,
        channel_count: importedProduct.default_channels?.length || 0,
        ko_count: importedProduct.communication_objects?.length || 0,
        param_count: importedProduct.parameters?.length || 0,
      })
      setSelectedProduct(importedProduct)
      setDeviceName(importedProduct.name)
      // Bei neu importiertem Produkt Adresse zunächst leer lassen (Unadressiert)
      setDeviceAddress('')
      setCatalogMode('local')
      setSyncStatusMessage(
        t('catalog.downloadedToast', {
          name: importedProduct.name,
          orderNumber: importedProduct.order_number,
        })
      )
    } catch (err: any) {
      console.error('Online import error:', err)
      setCatalogError(err.message || t('catalog.errDownloadDevice'))
    } finally {
      setIsImportingOnline(null)
    }
  }

  // Effect to automatically search online catalog when switching to online mode or search changes
  useEffect(() => {
    if (tab === 'knxprod' && catalogMode === 'online') {
      const timer = setTimeout(() => {
        void handleSearchOnline(knxprodSearch)
      }, 300)
      return () => clearTimeout(timer)
    }
  }, [tab, catalogMode, knxprodSearch, handleSearchOnline])

  // Quick Templates Tab State
  const [templateSearch, setTemplateSearch] = useState('')
  const [selectedManufacturer] = useState<string>('all')
  const [selectedTrade] = useState<string>('all')
  const [selectedTemplate, setSelectedTemplate] = useState<CatalogDeviceTemplate | null>(null)

  // Common Device Config Fields
  const [deviceAddress, setDeviceAddress] = useState('')
  const [deviceName, setDeviceName] = useState('')
  const [selectedRoomId, setSelectedRoomId] = useState<string>(currentRoomId || '')

  // Custom Device Tab State
  const [customName, setCustomName] = useState('')
  const [customManufacturer, setCustomManufacturer] = useState('')
  const [customModel, setCustomModel] = useState('')
  const [customAddress, setCustomAddress] = useState('')
  const [customRoomId, setCustomRoomId] = useState<string>(currentRoomId || '')
  const [customChannels, setCustomChannels] = useState<
    Array<{ channel_code: string; name: string; channel_type: ChannelType }>
  >([
    { channel_code: 'Kanal A', name: 'Kanal A Last', channel_type: 'SwitchOutput' },
    { channel_code: 'Kanal B', name: 'Kanal B Last', channel_type: 'SwitchOutput' },
  ])

  const loadKnxprodCatalog = useCallback(async () => {
    setIsLoadingCatalog(true)
    setCatalogError(null)
    try {
      const products = await fetchCatalogProducts()
      setKnxprodProducts(products)
      setSelectedSummary((prev) => {
        if (!prev && products.length > 0) {
          void handleSelectProduct(products[0])
        }
        return prev
      })
    } catch (err: any) {
      console.warn('Could not load knxprod catalog products:', err)
      setCatalogError(err.message || 'Katalog konnte nicht geladen werden.')
    } finally {
      setIsLoadingCatalog(false)
    }
  }, [])

  // Load catalog products from backend only on false -> true open transition
  useEffect(() => {
    if (isOpen && !wasOpenRef.current) {
      void loadKnxprodCatalog()
      const nextAddr = getNextIndividualAddress(existingDevices)
      setDeviceAddress(nextAddr)
      setCustomAddress(nextAddr)
      setSelectedRoomId(currentRoomId || '')
      setCustomRoomId(currentRoomId || '')

      setSelectedTemplate((prev) => prev || (HARDWARE_CATALOG.length > 0 ? HARDWARE_CATALOG[0] : null))
    }
    wasOpenRef.current = isOpen
  }, [isOpen, existingDevices, currentRoomId, loadKnxprodCatalog])

  const handleDownloadDefaultDatabase = async () => {
    setIsDownloadingDefault(true)
    setSyncStatusMessage(null)
    try {
      const res = await downloadDefaultCatalog()
      await loadKnxprodCatalog()
      setSyncStatusMessage(res.message || `${res.loaded_count} Produkte geladen.`)
    } catch (err: any) {
      setSyncStatusMessage(`Fehler beim Laden: ${err.message}`)
    } finally {
      setIsDownloadingDefault(false)
    }
  }

  const handleSyncProjectWithCatalog = async () => {
    setIsSyncingProject(true)
    setSyncStatusMessage(null)
    try {
      const res = await syncProjectWithCatalog()
      setSyncStatusMessage(res.message || t('catalog.syncedCountToast', { count: res.enriched_count }))
    } catch (err: any) {
      setSyncStatusMessage(t('catalog.syncErrorToast', { error: err.message }))
    } finally {
      setIsSyncingProject(false)
    }
  }

  const handleSelectProduct = async (summary: CatalogProductSummary) => {
    const reqSeq = ++productDetailSeqRef.current
    setSelectedSummary(summary)
    setDeviceName(summary.name)
    setIsLoadingProductDetail(true)
    try {
      const detail = await fetchCatalogProduct(summary.id)
      if (reqSeq !== productDetailSeqRef.current) return
      setSelectedProduct(detail)
    } catch (err) {
      if (reqSeq !== productDetailSeqRef.current) return
      console.warn('Konnte Produktdetails nicht laden:', err)
    } finally {
      if (reqSeq === productDetailSeqRef.current) {
        setIsLoadingProductDetail(false)
      }
    }
  }

  const handleSelectTemplate = (tpl: CatalogDeviceTemplate) => {
    setSelectedTemplate(tpl)
    setDeviceName(tpl.name)
  }

  // Handle .knxprod or .yaml file upload
  const handleFileUpload = async (file: File) => {
    const lowerName = file.name.toLowerCase()
    if (lowerName.endsWith('.vd4') || lowerName.endsWith('.vd_') || lowerName.endsWith('.vd3') || lowerName.endsWith('.vd2') || lowerName.endsWith('.vd1')) {
      dialog.toast(t('catalog.alertLegacyEtsFormat', { name: file.name }), 'warning')
      return
    }

    const isYaml = lowerName.endsWith('.yaml') || lowerName.endsWith('.yml')
    const isKnxprod = lowerName.endsWith('.knxprod') || lowerName.endsWith('.zip')

    if (!isYaml && !isKnxprod) {
      dialog.toast(t('catalog.alertInvalidCatalogFile'), 'warning')
      return
    }

    setIsUploading(true)
    setCatalogError(null)

    // Handle YAML device definition directly
    if (isYaml) {
      try {
        const imported = await importYamlFile(file)
        await loadKnxprodCatalog()
        setLastImportedProductId(imported.id)
        handleSelectProduct(imported)
        setDeviceAddress('')
        setSyncStatusMessage(
          t('catalog.yamlImportedToast', {
            name: imported.name,
            orderNumber: imported.order_number,
          })
        )
      } catch (err: any) {
        console.error('YAML Import error:', err)
        setCatalogError(err.message || t('catalog.errParseYaml'))
      } finally {
        setIsUploading(false)
      }
      return
    }

    // Handle .knxprod binary archive
    try {
      const reader = new FileReader()
      reader.onload = async (e) => {
        try {
          const result = e.target?.result as string
          // Remove Data URL prefix: data:application/...;base64,
          const base64 = result.includes(',') ? result.split(',')[1] : result
          const imported = await importKnxprodFile(undefined, base64)
          await loadKnxprodCatalog()
          if (imported.length > 0) {
            setLastImportedProductId(imported[0].id)
            handleSelectProduct(imported[0])
            setDeviceAddress('')
            setSyncStatusMessage(`${imported.length} Produkt(e) aus .knxprod erfolgreich importiert!`)
          }
        } catch (err: any) {
          console.error('Import error:', err)
          setCatalogError(err.message || 'Fehler beim Parsen der .knxprod Datei.')
        } finally {
          setIsUploading(false)
        }
      }
      reader.readAsDataURL(file)
    } catch (err: any) {
      setCatalogError(err.message)
      setIsUploading(false)
    }
  }

  // Drag & drop handlers
  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault()
    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      handleFileUpload(e.dataTransfer.files[0])
    }
  }

  // Filtered .knxprod products
  const filteredKnxprod = useMemo(() => {
    return knxprodProducts.filter((p) => {
      const q = knxprodSearch.toLowerCase().trim()
      const matchesSearch =
        !q ||
        p.name.toLowerCase().includes(q) ||
        p.order_number.toLowerCase().includes(q) ||
        p.manufacturer.toLowerCase().includes(q) ||
        p.application_program.toLowerCase().includes(q)

      const matchesManufacturer =
        selectedKnxprodManufacturer === 'all' ||
        p.manufacturer === selectedKnxprodManufacturer

      return matchesSearch && matchesManufacturer
    })
  }, [knxprodProducts, knxprodSearch, selectedKnxprodManufacturer])

  // Manufacturers in .knxprod catalog
  const knxprodManufacturers = useMemo(() => {
    const set = new Set<string>()
    knxprodProducts.forEach((p) => set.add(p.manufacturer))
    return Array.from(set)
  }, [knxprodProducts])

  // Filtered Template Devices
  const filteredTemplates = useMemo(() => {
    return HARDWARE_CATALOG.filter((item) => {
      const matchesSearch =
        templateSearch.trim() === '' ||
        item.name.toLowerCase().includes(templateSearch.toLowerCase()) ||
        item.model.toLowerCase().includes(templateSearch.toLowerCase()) ||
        item.manufacturer.toLowerCase().includes(templateSearch.toLowerCase()) ||
        item.description.toLowerCase().includes(templateSearch.toLowerCase())

      const matchesManufacturer =
        selectedManufacturer === 'all' || item.manufacturer === selectedManufacturer

      const matchesTrade = selectedTrade === 'all' || item.trade === selectedTrade

      return matchesSearch && matchesManufacturer && matchesTrade
    })
  }, [templateSearch, selectedManufacturer, selectedTrade])

  // Submit from .knxprod Catalog
  const handleSubmitKnxprod = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!selectedSummary) return

    const targetAddr = deviceAddress.trim() || '-.-.-'
    try {
      const dev = await createDeviceFromProduct(
        selectedSummary.id,
        targetAddr,
        deviceName.trim() || selectedSummary.name,
        selectedRoomId || undefined
      )
      onAddDevice(dev)
      onClose()
    } catch (err: any) {
      console.error('Failed to create device from product:', err)
      // Fallback local creation if selectedProduct was loaded
      if (selectedProduct) {
        const devId = crypto.randomUUID()
        const channels: DeviceChannel[] = selectedProduct.default_channels.map((ch) => ({
          id: crypto.randomUUID(),
          device_id: devId,
          channel_code: ch.channel_code,
          name: ch.name,
          channel_type: ch.channel_type,
          room_id: selectedRoomId || null,
          position: null,
        }))

        const device: KnxDevice = {
          id: devId,
          individual_address: targetAddr,
          manufacturer: selectedProduct.manufacturer,
          model: selectedProduct.order_number,
          name: deviceName.trim() || selectedProduct.name,
          channels,
          position: null,
          order_number: selectedProduct.order_number,
          application_program: selectedProduct.application_program,
          mask_version: selectedProduct.mask_version,
          bus_current_ma: selectedProduct.bus_current_ma,
          communication_objects: selectedProduct.communication_objects,
          parameters: selectedProduct.parameters,
        }
        onAddDevice(device)
        onClose()
      }
    }
  }

  // Submit from Quick Templates
  const handleSubmitTemplate = (e: React.FormEvent) => {
    e.preventDefault()
    if (!selectedTemplate) return

    const targetAddr = deviceAddress.trim() || '-.-.-'
    const device = createDeviceFromTemplate(
      selectedTemplate,
      targetAddr,
      deviceName.trim() || selectedTemplate.name,
      selectedRoomId || null
    )

    onAddDevice(device)
    onClose()
  }

  // Add Row to Custom Channels
  const handleAddCustomChannel = () => {
    const nextLetter = String.fromCharCode(65 + customChannels.length)
    setCustomChannels((prev) => [
      ...prev,
      {
        channel_code: `Kanal ${nextLetter}`,
        name: `Ausgang ${nextLetter}`,
        channel_type: 'SwitchOutput',
      },
    ])
  }

  const handleRemoveCustomChannel = (idx: number) => {
    if (customChannels.length <= 1) return
    setCustomChannels((prev) => prev.filter((_, i) => i !== idx))
  }

  // Submit Custom Device
  const handleSubmitCustom = (e: React.FormEvent) => {
    e.preventDefault()
    if (!customName.trim()) return

    const targetAddr = customAddress.trim() || '-.-.-'
    const deviceId = crypto.randomUUID()
    const channels: DeviceChannel[] = customChannels.map((c) => ({
      id: crypto.randomUUID(),
      device_id: deviceId,
      channel_code: c.channel_code,
      name: c.name,
      channel_type: c.channel_type,
      room_id: customRoomId || null,
      position: null,
    }))

    const device: KnxDevice = {
      id: deviceId,
      individual_address: targetAddr,
      manufacturer: customManufacturer.trim() || 'Generisch',
      model: customModel.trim() || t('catalog.defaultCustomModel'),
      name: customName.trim(),
      channels,
      position: null,
      communication_objects: [],
      parameters: [],
    }

    onAddDevice(device)
    onClose()
  }

  if (!isOpen) return null

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/80 backdrop-blur-sm animate-in fade-in duration-200">
      <div className="flex flex-col w-full max-w-5xl h-[88vh] bg-slate-900 border border-slate-800 rounded-2xl shadow-2xl overflow-hidden">
        {/* Modal Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-slate-800 bg-slate-950/50">
          <div className="flex items-center gap-3">
            <div className="p-2.5 rounded-xl bg-sky-500/10 border border-sky-500/20 text-sky-400">
              <Cpu className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-base font-bold text-slate-100 flex items-center gap-2">
                {t('catalog.title')}
                <span className="text-[11px] font-normal px-2 py-0.5 rounded-full bg-sky-950 text-sky-300 border border-sky-800/60 font-mono">
                  .knxprod {t('catalog.title')}
                </span>
              </h2>
              <p className="text-xs text-slate-400">
                {t('catalog.modalSubtitle')}
              </p>
            </div>
          </div>

          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-100 hover:bg-slate-800 transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Tab Selector */}
        <div className="flex border-b border-slate-800 bg-slate-950/60 px-6 text-xs font-semibold shrink-0">
          <button
            onClick={() => setTab('knxprod')}
            className={`py-3 px-4 border-b-2 transition-colors flex items-center gap-2 ${
              tab === 'knxprod'
                ? 'border-sky-500 text-sky-400 font-bold'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <Sparkles className="w-4 h-4 text-sky-400" />
            <span>{t('catalog.tabKnxprodYaml')}</span>
            <span className="px-1.5 py-0.2 rounded-full text-[10px] bg-sky-950 text-sky-300 border border-sky-800">
              {knxprodProducts.length}
            </span>
          </button>

          <button
            onClick={() => setTab('templates')}
            className={`py-3 px-4 border-b-2 transition-colors flex items-center gap-2 ${
              tab === 'templates'
                ? 'border-sky-500 text-sky-400 font-bold'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <Building className="w-4 h-4" />
            <span>{t('catalog.tabTemplates')}</span>
          </button>

          <button
            onClick={() => setTab('custom')}
            className={`py-3 px-4 border-b-2 transition-colors flex items-center gap-2 ${
              tab === 'custom'
                ? 'border-sky-500 text-sky-400 font-bold'
                : 'border-transparent text-slate-400 hover:text-slate-200'
            }`}
          >
            <Sliders className="w-4 h-4" />
            <span>{t('catalog.tabCustom')}</span>
          </button>
        </div>

        {/* TAB 1: KNXPROD & YAML CATALOG */}
        {tab === 'knxprod' && (
          <div className="flex-1 flex overflow-hidden">
            {/* Left: Device List, Search & Upload */}
            <div className="w-7/12 border-r border-slate-800 flex flex-col p-4 space-y-3 overflow-hidden">
              {/* Mode Toggle: Local vs Online Cloud */}
              <div className="flex items-center justify-between pb-1">
                <div className="flex items-center gap-1 bg-slate-900/90 p-0.5 rounded-xl border border-slate-800 text-xs shadow-inner">
                  <button
                    type="button"
                    onClick={() => setCatalogMode('local')}
                    className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition-all font-medium ${
                      catalogMode === 'local'
                        ? 'bg-sky-600 text-white shadow-sm font-semibold'
                        : 'text-slate-400 hover:text-slate-200'
                    }`}
                  >
                    <Database className="w-3.5 h-3.5" />
                    <span>{t('catalog.localSaved', { count: knxprodProducts.length })}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setCatalogMode('online')
                    }}
                    className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg transition-all font-medium ${
                      catalogMode === 'online'
                        ? 'bg-sky-600 text-white shadow-sm font-semibold'
                        : 'text-slate-400 hover:text-slate-200'
                    }`}
                  >
                    <Globe className="w-3.5 h-3.5 text-sky-300" />
                    <span>{t('catalog.onlineCatalog')}</span>
                  </button>
                </div>
                <span className="text-[10px] text-slate-500 font-mono hidden sm:inline">
                  .knxprod &amp; .yaml
                </span>
              </div>
              {/* Search & Drag-Drop Upload Area */}
              <div className="space-y-2">
                <div className="flex gap-2">
                  <div className="relative flex-1">
                    <Search className="w-4 h-4 text-slate-500 absolute left-3 top-2.5" />
                    <input
                      type="text"
                      placeholder={
                        catalogMode === 'online'
                          ? t('catalog.searchOnlinePlaceholder')
                          : t('catalog.searchLocalPlaceholder')
                      }
                      value={knxprodSearch}
                      onChange={(e) => setKnxprodSearch(e.target.value)}
                      className="w-full bg-slate-950 border border-slate-700/80 rounded-xl pl-9 pr-3 py-2 text-xs text-slate-200 placeholder:text-slate-500 outline-none focus:border-sky-500"
                    />
                  </div>

                  <input
                    type="file"
                    ref={fileInputRef}
                    accept=".knxprod,.yaml,.yml,.zip"
                    onChange={(e) => {
                      if (e.target.files && e.target.files.length > 0) {
                        handleFileUpload(e.target.files[0])
                      }
                    }}
                    className="hidden"
                  />

                  {catalogMode === 'local' && (
                    <>
                      <button
                        type="button"
                        onClick={handleDownloadDefaultDatabase}
                        disabled={isDownloadingDefault || isLoadingCatalog}
                        className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold transition-colors shrink-0 shadow-sm disabled:opacity-50"
                        title={t('catalog.loadDatabaseBtn')}
                      >
                        {isDownloadingDefault ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <Database className="w-3.5 h-3.5" />
                        )}
                        <span>{t('catalog.loadDatabaseBtn')}</span>
                      </button>

                      <button
                        type="button"
                        onClick={handleSyncProjectWithCatalog}
                        disabled={isSyncingProject}
                        className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold transition-colors shrink-0 shadow-sm disabled:opacity-50"
                        title={t('catalog.syncProjectTooltip')}
                      >
                        {isSyncingProject ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <RefreshCw className="w-3.5 h-3.5" />
                        )}
                        <span>{t('catalog.syncProjectBtn')}</span>
                      </button>
                    </>
                  )}

                  <button
                    type="button"
                    onClick={() => fileInputRef.current?.click()}
                    disabled={isUploading}
                    className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold transition-colors shrink-0 shadow-sm disabled:opacity-50"
                    title={t('catalog.importKnxprod')}
                  >
                    {isUploading ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <Upload className="w-3.5 h-3.5" />
                    )}
                    <span>{t('catalog.importKnxprod')}</span>
                  </button>
                </div>

                {syncStatusMessage && (
                  <div className="flex items-center justify-between px-3 py-2 rounded-xl bg-emerald-950/40 border border-emerald-800/60 text-emerald-300 text-xs animate-in fade-in duration-150">
                    <span className="flex items-center gap-2">
                      <Sparkles className="w-4 h-4 text-emerald-400 shrink-0" />
                      {syncStatusMessage}
                    </span>
                    <button
                      type="button"
                      onClick={() => setSyncStatusMessage(null)}
                      className="text-emerald-400 hover:text-emerald-200 text-xs font-bold px-1"
                    >
                      ×
                    </button>
                  </div>
                )}

                {/* Dropzone Notice */}
                <div
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={handleDrop}
                  className="p-2.5 rounded-xl border border-dashed border-slate-800 bg-slate-950/40 text-center hover:border-sky-500/50 transition-colors cursor-pointer"
                  onClick={() => fileInputRef.current?.click()}
                >
                  <p className="text-[11px] text-slate-400">
                    <span className="font-semibold text-sky-400">.knxprod oder .yaml / .yml hier ablegen</span> oder klicken zum Durchsuchen
                  </p>
                </div>
              </div>

              {/* Manufacturer Pills (only in local mode) */}
              {catalogMode === 'local' && knxprodManufacturers.length > 0 && (
                <div className="flex flex-wrap gap-1.5 text-[11px]">
                  <button
                    onClick={() => setSelectedKnxprodManufacturer('all')}
                    className={`px-2.5 py-1 rounded-lg transition-colors ${
                      selectedKnxprodManufacturer === 'all'
                        ? 'bg-sky-500 text-slate-950 font-bold'
                        : 'bg-slate-800 text-slate-400 hover:text-slate-200'
                    }`}
                  >
                    Alle ({knxprodProducts.length})
                  </button>
                  {knxprodManufacturers.map((m) => (
                    <button
                      key={m}
                      onClick={() => setSelectedKnxprodManufacturer(m)}
                      className={`px-2.5 py-1 rounded-lg transition-colors ${
                        selectedKnxprodManufacturer === m
                          ? 'bg-sky-500 text-slate-950 font-bold'
                          : 'bg-slate-800 text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      {m.replace(' Technologies', '')}
                    </button>
                  ))}
                </div>
              )}

              {/* Product Card List */}
              <div className="flex-1 overflow-y-auto space-y-2 pr-1">
                {catalogMode === 'local' ? (
                  isLoadingCatalog ? (
                    <div className="flex flex-col items-center justify-center h-48 text-slate-400 gap-2">
                      <Loader2 className="w-6 h-6 animate-spin text-sky-400" />
                      <span className="text-xs">{t('catalog.loadingCatalog')}</span>
                    </div>
                  ) : filteredKnxprod.length === 0 ? (
                    <div className="text-center py-10 px-4 rounded-xl bg-slate-950/40 border border-slate-800/80 space-y-3">
                      <div className="text-slate-400 text-xs">
                        {knxprodSearch.trim()
                          ? t('catalog.noLocalMatches', { query: knxprodSearch })
                          : t('catalog.noLocalDevicesHint')}
                      </div>
                      {knxprodSearch.trim() && (
                        <button
                          type="button"
                          onClick={() => {
                            setCatalogMode('online')
                            handleSearchOnline(knxprodSearch)
                          }}
                          className="inline-flex items-center gap-2 px-3.5 py-1.5 rounded-lg bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold shadow transition-colors"
                        >
                          <Globe className="w-3.5 h-3.5" />
                          <span>{t('catalog.searchOnlineForBtn', { query: knxprodSearch })}</span>
                        </button>
                      )}
                    </div>
                  ) : (
                    filteredKnxprod.map((prod) => {
                      const isSelected = selectedSummary?.id === prod.id
                      const isNewlyImported = lastImportedProductId === prod.id

                      return (
                        <div
                          key={prod.id}
                          onClick={() => handleSelectProduct(prod)}
                          className={`p-3 rounded-xl border transition-all cursor-pointer flex flex-col gap-2 ${
                            isSelected
                              ? 'bg-sky-950/40 border-sky-500 shadow-md'
                              : isNewlyImported
                              ? 'bg-emerald-950/30 border-emerald-500/60 shadow-md shadow-emerald-950/30'
                              : 'bg-slate-950/40 border-slate-800/80 hover:border-slate-700 hover:bg-slate-950'
                          }`}
                        >
                          <div className="flex items-start justify-between">
                            <div>
                              <div className="flex items-center gap-1.5">
                                <span className="text-xs font-bold text-slate-200">
                                  {prod.name}
                                </span>
                                {isNewlyImported && (
                                  <span className="text-[9px] font-bold px-1.5 py-0.2 rounded bg-emerald-500/20 text-emerald-400 border border-emerald-500/40 animate-pulse">
                                    {t('catalog.newlyImportedBadge')}
                                  </span>
                                )}
                              </div>
                              <div className="flex items-center gap-2 mt-0.5">
                                <span className="text-[11px] font-mono text-sky-400 font-semibold">
                                  {prod.order_number}
                                </span>
                                <span className="text-[10px] text-slate-400">
                                  • {prod.manufacturer}
                                </span>
                              </div>
                            </div>

                            {/* Badges for KOs and Parameters from lightweight summary */}
                            <div className="flex items-center gap-1.5 shrink-0">
                              <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-slate-800 text-sky-300 border border-slate-700">
                                {prod.ko_count} KOs
                              </span>
                              <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-slate-800 text-emerald-300 border border-slate-700">
                                {prod.param_count} Param
                              </span>
                            </div>
                          </div>

                          {prod.application_program && (
                            <div className="text-[10px] text-slate-500 truncate font-mono">
                              App: {prod.application_program}
                            </div>
                          )}
                        </div>
                      )
                    })
                  )
                ) : (
                  /* Online Catalog View */
                  isLoadingOnline ? (
                    <div className="flex flex-col items-center justify-center h-48 text-slate-400 gap-2">
                      <Loader2 className="w-6 h-6 animate-spin text-sky-400" />
                      <span className="text-xs">{t('catalog.searchingOnlineCatalog')}</span>
                    </div>
                  ) : onlineError ? (
                    <div className="p-4 bg-red-950/40 border border-red-500/40 rounded-xl text-xs text-red-300 space-y-2">
                      <div className="flex items-center gap-2 font-semibold">
                        <AlertCircle className="w-4 h-4 text-red-400" />
                        <span>{t('catalog.onlineQueryErrorTitle')}</span>
                      </div>
                      <p className="text-[11px] text-red-400">{onlineError}</p>
                      <button
                        type="button"
                        onClick={() => handleSearchOnline(knxprodSearch)}
                        className="px-2.5 py-1 bg-red-900/60 hover:bg-red-800 rounded-lg text-white text-[11px] font-medium transition-colors"
                      >
                        {t('programming.retryJob')}
                      </button>
                    </div>
                  ) : onlineProducts.length === 0 ? (
                    <div className="text-center py-12 text-slate-500 text-xs italic space-y-1">
                      <div>{t('catalog.noOnlineProductsFound')}</div>
                      <div className="text-[11px]">{t('catalog.onlineEmptyHint')}</div>
                    </div>
                  ) : (
                    onlineProducts.map((dev) => (
                      <div
                        key={dev.id}
                        className="p-3 rounded-xl border border-slate-800/80 bg-slate-950/40 hover:border-slate-700 hover:bg-slate-950 transition-all flex flex-col gap-2"
                      >
                        <div className="flex items-start justify-between">
                          <div>
                            <div className="flex items-center gap-1.5">
                              <span className="text-xs font-bold text-slate-200">{dev.name}</span>
                            </div>
                            <div className="flex items-center gap-2 mt-0.5">
                              <span className="text-[11px] font-mono text-sky-400 font-semibold">{dev.order_number}</span>
                              <span className="text-[10px] text-slate-400">• {dev.manufacturer.name}</span>
                            </div>
                          </div>
                          <div className="flex items-center gap-1.5 shrink-0">
                            <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-slate-800 text-sky-300 border border-slate-700">
                              {dev.com_objects_count} KOs
                            </span>
                            <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-slate-800 text-emerald-300 border border-slate-700">
                              {dev.parameters_count} Params
                            </span>
                          </div>
                        </div>

                        <div className="flex items-center justify-between pt-1 border-t border-slate-800/60">
                          <span className="text-[10px] text-slate-400 flex items-center gap-1">
                            <Globe className="w-3 h-3 text-sky-400" />
                            db.konfix.sduni.de YAML
                          </span>
                          <button
                            type="button"
                            disabled={isImportingOnline === dev.order_number}
                            onClick={() => handleImportOnlineDevice(dev)}
                            className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-sky-600 hover:bg-sky-500 disabled:opacity-50 text-white text-[11px] font-semibold transition-colors shadow-sm"
                          >
                            {isImportingOnline === dev.order_number ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <DownloadCloud className="w-3 h-3" />
                            )}
                            <span>{t('catalog.downloadAndSelect')}</span>
                          </button>
                        </div>
                      </div>
                    ))
                  )
                )}
              </div>
            </div>

            {/* Right: Selected Product Configuration & KO/Param Preview */}
            <div className="w-5/12 flex flex-col p-5 bg-slate-950/40 overflow-y-auto space-y-4">
              {selectedSummary ? (
                <form onSubmit={handleSubmitKnxprod} className="flex-1 flex flex-col justify-between space-y-4">
                  <div className="space-y-4">
                    {/* Selected Header */}
                    <div className="p-3.5 rounded-xl border border-slate-800 bg-slate-900 space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
                          {t('catalog.selectedDeviceLabel')}
                        </span>
                        <span className="font-mono text-xs font-bold text-sky-400">
                          {selectedSummary.order_number}
                        </span>
                      </div>
                      <div className="text-sm font-bold text-slate-100">
                        {selectedSummary.name}
                      </div>
                      <div className="flex flex-wrap gap-2 text-[10px] text-slate-400 pt-1 border-t border-slate-800">
                        <span>{t('catalog.maskLabel')} {selectedSummary.mask_version}</span>
                        <span>•</span>
                        <span>{t('catalog.busCurrentLabel')} {selectedSummary.bus_current_ma} mA</span>
                        <span>•</span>
                        <span>{t('catalog.channelsCount')}: {selectedSummary.channel_count}</span>
                      </div>
                    </div>

                    {/* Form Fields: Address, Name, Room */}
                    <div className="space-y-3 bg-slate-900/60 p-3.5 rounded-xl border border-slate-800">
                      <div>
                        <div className="flex items-center justify-between mb-1">
                          <label className="text-[11px] font-semibold text-slate-300">
                            {t('catalog.templatePhysicalAddress')}
                          </label>
                          <div className="flex items-center gap-1.5">
                            {deviceAddress ? (
                              <button
                                type="button"
                                onClick={() => setDeviceAddress('')}
                                className="text-[10px] text-amber-400 hover:text-amber-300 underline"
                              >
                                {t('catalog.leaveAddrEmptyBtn')}
                              </button>
                            ) : (
                              <button
                                type="button"
                                onClick={() => setDeviceAddress(getNextIndividualAddress(existingDevices))}
                                className="text-[10px] text-sky-400 hover:text-sky-300 underline"
                              >
                                {t('catalog.autoFillNextAddr')}
                              </button>
                            )}
                          </div>
                        </div>
                        <input
                          type="text"
                          placeholder={t('catalog.unassignedLater')}
                          value={deviceAddress}
                          onChange={(e) => setDeviceAddress(e.target.value)}
                          className={`w-full bg-slate-950 border rounded-lg px-3 py-1.5 text-xs font-mono font-bold outline-none transition-colors ${
                            !deviceAddress.trim()
                              ? 'border-red-500/60 text-red-400 placeholder:text-red-500/50 focus:border-red-400'
                              : 'border-slate-700 text-sky-400 focus:border-sky-500'
                          }`}
                        />
                        {!deviceAddress.trim() && (
                          <p className="text-[10px] text-red-400 mt-1 flex items-center gap-1 font-sans">
                            <span className="w-1.5 h-1.5 rounded-full bg-red-400 inline-block animate-pulse" />
                            {t('catalog.unaddressedHint')}
                          </p>
                        )}
                      </div>

                      <div>
                        <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                          {t('catalog.templateDeviceName')}
                        </label>
                        <input
                          type="text"
                          required
                          value={deviceName}
                          onChange={(e) => setDeviceName(e.target.value)}
                          className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-slate-200 outline-none focus:border-sky-500"
                        />
                      </div>

                      <div>
                        <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                          {t('catalog.roomOptionalLabel')}
                        </label>
                        <select
                          value={selectedRoomId}
                          onChange={(e) => setSelectedRoomId(e.target.value)}
                          className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-slate-200 outline-none focus:border-sky-500"
                        >
                          <option value="">{t('catalog.noRoomCentral')}</option>
                          {rooms.map((r) => (
                            <option key={r.id} value={r.id}>
                              {r.name}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>

                    {/* Preview Tabs: KOs & Parameters */}
                    <div className="space-y-2">
                      <div className="flex items-center justify-between border-b border-slate-800 pb-1">
                        <div className="flex gap-2">
                          <button
                            type="button"
                            onClick={() => setPreviewSubTab('kos')}
                            className={`text-[11px] font-semibold pb-1 border-b-2 transition-colors ${
                              previewSubTab === 'kos'
                                ? 'border-sky-500 text-sky-400'
                                : 'border-transparent text-slate-500 hover:text-slate-300'
                            }`}
                          >
                            {t('catalog.kosPreviewTab', { count: selectedProduct?.communication_objects.length ?? selectedSummary.ko_count })}
                          </button>
                          <button
                            type="button"
                            onClick={() => setPreviewSubTab('params')}
                            className={`text-[11px] font-semibold pb-1 border-b-2 transition-colors ${
                              previewSubTab === 'params'
                                ? 'border-emerald-500 text-emerald-400'
                                : 'border-transparent text-slate-500 hover:text-slate-300'
                            }`}
                          >
                            {t('catalog.paramsPreviewTab', { count: selectedProduct?.parameters.length ?? selectedSummary.param_count })}
                          </button>
                        </div>
                        {isLoadingProductDetail && (
                          <div className="flex items-center gap-1 text-[10px] text-sky-400">
                            <Loader2 className="w-3 h-3 animate-spin" />
                            <span>{t('common.loading')}</span>
                          </div>
                        )}
                      </div>

                      {isLoadingProductDetail && !selectedProduct ? (
                        <div className="flex flex-col items-center justify-center p-8 text-slate-400 gap-2">
                          <Loader2 className="w-5 h-5 animate-spin text-sky-400" />
                          <span className="text-xs">{t('catalog.loadingDetailsText')}</span>
                        </div>
                      ) : selectedProduct ? (

                      <div className="max-h-48 overflow-y-auto space-y-1 pr-1 text-xs">
                        {previewSubTab === 'kos' ? (
                          selectedProduct.communication_objects.slice(0, 15).map((ko) => (
                            <div
                              key={ko.number}
                              className="p-1.5 rounded bg-slate-900 border border-slate-800/80 flex items-center justify-between text-[11px]"
                            >
                              <div className="flex items-center gap-1.5 truncate">
                                <span className="font-mono text-slate-400 font-bold w-6">
                                  #{ko.number}
                                </span>
                                <span className="font-medium text-slate-200 truncate">
                                  {ko.object_text || ko.name}
                                </span>
                              </div>
                              <span className="font-mono text-[10px] text-sky-400 bg-sky-950 px-1 py-0.5 rounded border border-sky-800/40 shrink-0">
                                {ko.dpt}
                              </span>
                            </div>
                          ))
                        ) : (
                          selectedProduct.parameters.slice(0, 15).map((p) => (
                            <div
                              key={p.id}
                              className="p-1.5 rounded bg-slate-900 border border-slate-800/80 flex items-center justify-between text-[11px]"
                            >
                              <span className="text-slate-300 truncate max-w-[180px]">
                                {p.text || p.name}
                              </span>
                              <span className="font-mono text-[10px] text-emerald-400 shrink-0">
                                {p.value} {p.suffix || ''}
                              </span>
                            </div>
                          ))
                        )}
                        {(previewSubTab === 'kos'
                          ? selectedProduct.communication_objects.length
                          : selectedProduct.parameters.length) > 15 && (
                          <div className="text-[10px] text-center text-slate-500 pt-1 italic">
                            {t('catalog.moreEntriesCount', {
                              count:
                                (previewSubTab === 'kos'
                                  ? selectedProduct.communication_objects.length
                                  : selectedProduct.parameters.length) - 15,
                            })}
                          </div>
                        )}
                      </div>
                    ) : null}
                    </div>
                  </div>

                  {/* Submit Button */}
                  <button
                    type="submit"
                    className="w-full flex items-center justify-center gap-2 py-2.5 rounded-xl bg-sky-600 hover:bg-sky-500 text-white font-semibold text-xs transition-colors shadow-lg shadow-sky-950"
                  >
                    <Plus className="w-4 h-4" />
                    <span>{t('catalog.addDeviceToProjectBtn')}</span>
                  </button>
                </form>
              ) : (
                <div className="flex-1 flex flex-col items-center justify-center text-slate-500 text-xs italic">
                  {t('catalog.selectLeftHint')}
                </div>
              )}
            </div>
          </div>
        )}

        {/* TAB 2: QUICK TEMPLATES */}
        {tab === 'templates' && (
          <div className="flex-1 flex overflow-hidden">
            {/* Left: Device List & Search */}
            <div className="w-7/12 border-r border-slate-800 flex flex-col p-4 space-y-3 overflow-hidden">
              <div className="relative">
                <Search className="w-4 h-4 text-slate-500 absolute left-3 top-2.5" />
                <input
                  type="text"
                  placeholder={t('catalog.templateSearchPlaceholder')}
                  value={templateSearch}
                  onChange={(e) => setTemplateSearch(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-700/80 rounded-xl pl-9 pr-3 py-2 text-xs text-slate-200 placeholder:text-slate-500 outline-none focus:border-sky-500"
                />
              </div>

              {/* Template Device Cards Scroll */}
              <div className="flex-1 overflow-y-auto space-y-2 pr-1">
                {filteredTemplates.map((tpl) => {
                  const isSelected = selectedTemplate?.id === tpl.id

                  return (
                    <div
                      key={tpl.id}
                      onClick={() => handleSelectTemplate(tpl)}
                      className={`p-3 rounded-xl border transition-all cursor-pointer flex flex-col gap-2 ${
                        isSelected
                          ? 'bg-sky-950/40 border-sky-500 shadow-md'
                          : 'bg-slate-950/40 border-slate-800/80 hover:border-slate-700 hover:bg-slate-950'
                      }`}
                    >
                      <div className="flex items-start justify-between">
                        <div>
                          <span className="text-xs font-bold text-slate-200">{tpl.name}</span>
                          <div className="flex items-center gap-2 mt-0.5">
                            <span className="text-[11px] font-mono text-sky-400 font-semibold">
                              {tpl.model}
                            </span>
                            <span className="text-[10px] text-slate-400">• {tpl.manufacturer}</span>
                          </div>
                        </div>
                        <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-slate-800 text-slate-300">
                          {tpl.channels.length} {t('catalog.templateChannelsCount')}
                        </span>
                      </div>
                    </div>
                  )
                })}
              </div>
            </div>

            {/* Right: Selected Template Configuration */}
            <div className="w-5/12 flex flex-col p-5 bg-slate-950/40 overflow-y-auto space-y-4">
              {selectedTemplate ? (
                <form onSubmit={handleSubmitTemplate} className="flex-1 flex flex-col justify-between space-y-4">
                  <div className="space-y-4">
                    <div className="p-3.5 rounded-xl border border-slate-800 bg-slate-900 space-y-2">
                      <div className="text-sm font-bold text-slate-100">{selectedTemplate.name}</div>
                      <p className="text-xs text-slate-400">{selectedTemplate.description}</p>
                    </div>

                    <div className="space-y-3 bg-slate-900/60 p-3.5 rounded-xl border border-slate-800">
                      <div>
                        <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                          {t('catalog.templatePhysicalAddress')}
                        </label>
                        <input
                          type="text"
                          required
                          value={deviceAddress}
                          onChange={(e) => setDeviceAddress(e.target.value)}
                          className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-1.5 text-xs font-mono text-sky-400 font-bold outline-none focus:border-sky-500"
                        />
                      </div>

                      <div>
                        <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                          {t('catalog.templateDeviceName')}
                        </label>
                        <input
                          type="text"
                          required
                          value={deviceName}
                          onChange={(e) => setDeviceName(e.target.value)}
                          className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-slate-200 outline-none focus:border-sky-500"
                        />
                      </div>

                      <div>
                        <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                          {t('catalog.templateRoomSelect')}
                        </label>
                        <select
                          value={selectedRoomId}
                          onChange={(e) => setSelectedRoomId(e.target.value)}
                          className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-slate-200 outline-none focus:border-sky-500"
                        >
                          <option value="">{t('catalog.noRoomCentral')}</option>
                          {rooms.map((r) => (
                            <option key={r.id} value={r.id}>
                              {r.name}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>

                  <button
                    type="submit"
                    className="w-full flex items-center justify-center gap-2 py-2.5 rounded-xl bg-sky-600 hover:bg-sky-500 text-white font-semibold text-xs transition-colors shadow-lg shadow-sky-950"
                  >
                    <Plus className="w-4 h-4" />
                    <span>{t('catalog.templateAddBtn')}</span>
                  </button>
                </form>
              ) : null}
            </div>
          </div>
        )}

        {/* TAB 3: CUSTOM DEVICE */}
        {tab === 'custom' && (
          <form onSubmit={handleSubmitCustom} className="flex-1 flex flex-col p-6 space-y-4 overflow-y-auto">
            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                  {t('catalog.customDeviceName')}
                </label>
                <input
                  type="text"
                  required
                  value={customName}
                  onChange={(e) => setCustomName(e.target.value)}
                  placeholder={t('catalog.customDeviceNamePlaceholder')}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-xs text-slate-200 outline-none focus:border-sky-500"
                />
              </div>

              <div>
                <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                  {t('catalog.customDeviceAddress')}
                </label>
                <input
                  type="text"
                  required
                  value={customAddress}
                  onChange={(e) => setCustomAddress(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-xs font-mono text-sky-400 font-bold outline-none focus:border-sky-500"
                />
              </div>

              <div>
                <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                  {t('catalog.customDeviceManufacturer')}
                </label>
                <input
                  type="text"
                  value={customManufacturer}
                  onChange={(e) => setCustomManufacturer(e.target.value)}
                  placeholder={t('catalog.manufacturerPlaceholder')}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-xs text-slate-200 outline-none focus:border-sky-500"
                />
              </div>

              <div>
                <label className="text-[11px] font-semibold text-slate-300 block mb-1">
                  {t('catalog.customDeviceModel')}
                </label>
                <input
                  type="text"
                  value={customModel}
                  onChange={(e) => setCustomModel(e.target.value)}
                  placeholder={t('catalog.orderNumberPlaceholder')}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-xs text-slate-200 outline-none focus:border-sky-500"
                />
              </div>
            </div>

            {/* Channels Table */}
            <div className="space-y-2 pt-2 border-t border-slate-800">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-slate-200">
                  {t('catalog.customChannelsTitle')} ({customChannels.length})
                </span>
                <button
                  type="button"
                  onClick={handleAddCustomChannel}
                  className="flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-medium"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>{t('catalog.customAddChannelBtn')}</span>
                </button>
              </div>

              <div className="space-y-2 max-h-48 overflow-y-auto pr-1">
                {customChannels.map((c, i) => (
                  <div key={i} className="flex items-center gap-2 p-2 rounded-lg bg-slate-950 border border-slate-800">
                    <input
                      type="text"
                      value={c.channel_code}
                      onChange={(e) => {
                        const val = e.target.value
                        setCustomChannels((prev) =>
                          prev.map((item, idx) => (idx === i ? { ...item, channel_code: val } : item))
                        )
                      }}
                      className="w-24 bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs font-mono text-sky-400 font-bold"
                    />
                    <input
                      type="text"
                      value={c.name}
                      onChange={(e) => {
                        const val = e.target.value
                        setCustomChannels((prev) =>
                          prev.map((item, idx) => (idx === i ? { ...item, name: val } : item))
                        )
                      }}
                      className="flex-1 bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs text-slate-200"
                    />
                    <select
                      value={c.channel_type}
                      onChange={(e) => {
                        const val = e.target.value as ChannelType
                        setCustomChannels((prev) =>
                          prev.map((item, idx) => (idx === i ? { ...item, channel_type: val } : item))
                        )
                      }}
                      className="bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs text-slate-200"
                    >
                      <option value="SwitchOutput">{t('catalog.chSwitchOutput')}</option>
                      <option value="DimmerOutput">{t('catalog.chDimmerOutput')}</option>
                      <option value="BlindOutput">{t('catalog.chBlindOutput')}</option>
                      <option value="HeatingOutput">{t('catalog.chHeatingOutput')}</option>
                      <option value="PushButtonInput">{t('catalog.chPushButtonInput')}</option>
                      <option value="PresenceSensorInput">{t('catalog.chPresenceInput')}</option>
                      <option value="TempSensorInput">{t('catalog.chTempInput')}</option>
                    </select>
                    {customChannels.length > 1 && (
                      <button
                        type="button"
                        onClick={() => handleRemoveCustomChannel(i)}
                        className="p-1 text-slate-500 hover:text-red-400"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>

            <div className="pt-4 flex justify-end">
              <button
                type="submit"
                className="px-5 py-2.5 rounded-xl bg-sky-600 hover:bg-sky-500 text-white text-xs font-semibold shadow-lg shadow-sky-950"
              >
                {t('catalog.customCreateDeviceBtn')}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  )
}
