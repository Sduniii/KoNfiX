// =========================================================================
// KNX Datapoint Types (DPT) Registry & Value Formatter
// Based on KNX Standard 03_07_02 Datapoint Types v02.02.01 & knx_master.xml
// =========================================================================

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DptMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
    pub format: &'static str,
    pub is_float: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub category: &'static str,
}

macro_rules! dpt {
    ($id:expr, $name:expr, $desc:expr, $unit:expr, $fmt:expr, $float:expr, $min:expr, $max:expr, $step:expr, $cat:expr) => {
        DptMeta {
            id: $id,
            name: $name,
            description: $desc,
            unit: $unit,
            format: $fmt,
            is_float: $float,
            min: $min,
            max: $max,
            step: $step,
            category: $cat,
        }
    };
}

pub static STANDARD_DPTS: &[DptMeta] = &[
    // --- DPT 1: 1-Bit Boolean (26 subtypes) ---
    dpt!("1.001", "DPT_Switch", "Schalten (Aus / Ein)", "", "1-Bit (0=Aus, 1=Ein)", false, Some(0.0), Some(1.0), Some(1.0), "Beleuchtung / Schalten"),
    dpt!("1.002", "DPT_Bool", "Boolesch (Falsch / Wahr)", "", "1-Bit (0=Falsch, 1=Wahr)", false, Some(0.0), Some(1.0), Some(1.0), "Logik"),
    dpt!("1.003", "DPT_Enable", "Freigabe (Gesperrt / Freigegeben)", "", "1-Bit (0=Sperren, 1=Freigeben)", false, Some(0.0), Some(1.0), Some(1.0), "Sicherheit / Sperre"),
    dpt!("1.004", "DPT_Ramp", "Rampe (Keine Rampe / Rampe)", "", "1-Bit (0=Keine Rampe, 1=Rampe)", false, Some(0.0), Some(1.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("1.005", "DPT_Alarm", "Alarm (Kein Alarm / Alarm)", "", "1-Bit (0=Kein Alarm, 1=Alarm)", false, Some(0.0), Some(1.0), Some(1.0), "Sicherheit / Alarm"),
    dpt!("1.006", "DPT_BinaryValue", "Binärwert (Niedrig / Hoch)", "", "1-Bit (0=Niedrig, 1=Hoch)", false, Some(0.0), Some(1.0), Some(1.0), "Allgemein"),
    dpt!("1.007", "DPT_Step", "Schritt (Verringern / Erhöhen)", "", "1-Bit (0=Verringern, 1=Erhöhen)", false, Some(0.0), Some(1.0), Some(1.0), "Allgemein"),
    dpt!("1.008", "DPT_UpDown", "Auf / Ab (Fahrbefehl)", "", "1-Bit (0=Auf, 1=Ab)", false, Some(0.0), Some(1.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("1.009", "DPT_OpenClose", "Öffnen / Schließen", "", "1-Bit (0=Öffnen, 1=Schließen)", false, Some(0.0), Some(1.0), Some(1.0), "Sonnenschutz / Fenster"),
    dpt!("1.010", "DPT_Start", "Start / Stop", "", "1-Bit (0=Stop, 1=Start)", false, Some(0.0), Some(1.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("1.011", "DPT_State", "Zustand (Inaktiv / Aktiv)", "", "1-Bit (0=Inaktiv, 1=Aktiv)", false, Some(0.0), Some(1.0), Some(1.0), "Status"),
    dpt!("1.012", "DPT_Invert", "Invertierung (Nicht invertiert / Invertiert)", "", "1-Bit (0=Nicht invertiert, 1=Invertiert)", false, Some(0.0), Some(1.0), Some(1.0), "Logik"),
    dpt!("1.013", "DPT_DimSendStyle", "Dimm-Sendestil (Start/Stop / Zyklisch)", "", "1-Bit (0=Start/Stop, 1=Zyklisch)", false, Some(0.0), Some(1.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("1.014", "DPT_InputSource", "Eingangsquelle (Fest / Berechnet)", "", "1-Bit (0=Fest, 1=Berechnet)", false, Some(0.0), Some(1.0), Some(1.0), "Allgemein"),
    dpt!("1.015", "DPT_Reset", "Zurücksetzen (Keine Aktion / Reset)", "", "1-Bit (0=Keine Aktion, 1=Reset)", false, Some(0.0), Some(1.0), Some(1.0), "System"),
    dpt!("1.016", "DPT_Ack", "Quittierung (Keine Aktion / Quittieren)", "", "1-Bit (0=Keine Aktion, 1=Quittieren)", false, Some(0.0), Some(1.0), Some(1.0), "Sicherheit / Alarm"),
    dpt!("1.017", "DPT_Trigger", "Trigger (0 / 1)", "", "1-Bit (0=Trigger, 1=Trigger)", false, Some(0.0), Some(1.0), Some(1.0), "Allgemein"),
    dpt!("1.018", "DPT_Occupancy", "Präsenz (Nicht belegt / Belegt)", "", "1-Bit (0=Abwesend, 1=Anwesend)", false, Some(0.0), Some(1.0), Some(1.0), "Sensorik / Präsenz"),
    dpt!("1.019", "DPT_Window_Door", "Fenster / Türkontakt", "", "1-Bit (0=Geschlossen, 1=Offen)", false, Some(0.0), Some(1.0), Some(1.0), "Sicherheit / Fenster"),
    dpt!("1.021", "DPT_LogicalFunction", "Logische Funktion (ODER / UND)", "", "1-Bit (0=ODER, 1=UND)", false, Some(0.0), Some(1.0), Some(1.0), "Logik"),
    dpt!("1.022", "DPT_Scene_AB", "Szene A / B", "", "1-Bit (0=Szene A, 1=Szene B)", false, Some(0.0), Some(1.0), Some(1.0), "Szenen"),
    dpt!("1.023", "DPT_ShutterBlinds_Mode", "Rollladen-/Jalousiemodus", "", "1-Bit (0=Rollladen, 1=Jalousie)", false, Some(0.0), Some(1.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("1.024", "DPT_DayNight", "Tag / Nacht", "", "1-Bit (0=Tag, 1=Nacht)", false, Some(0.0), Some(1.0), Some(1.0), "Zeitsteuerung"),
    dpt!("1.100", "DPT_Heat_Cool", "Kühlen / Heizen", "", "1-Bit (0=Kühlen, 1=Heizen)", false, Some(0.0), Some(1.0), Some(1.0), "Klima / Heizung"),
    dpt!("1.1200", "DPT_ConsumerProducer", "Verbraucher / Erzeuger", "", "1-Bit (0=Verbraucher, 1=Erzeuger)", false, Some(0.0), Some(1.0), Some(1.0), "Energie / Messung"),
    dpt!("1.1201", "DPT_EnergyDirection", "Energierichtung (Positiv / Negativ)", "", "1-Bit (0=Positiv, 1=Negativ)", false, Some(0.0), Some(1.0), Some(1.0), "Energie / Messung"),

    // --- DPT 2: 2-Bit Control / Zwangsführung (12 subtypes) ---
    dpt!("2.001", "DPT_Switch_Control", "Schalten Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Aus/Ein)", false, Some(0.0), Some(3.0), Some(1.0), "Beleuchtung / Zwangsführung"),
    dpt!("2.002", "DPT_Bool_Control", "Boolesch Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Falsch/Wahr)", false, Some(0.0), Some(3.0), Some(1.0), "Logik / Zwangsführung"),
    dpt!("2.003", "DPT_Enable_Control", "Freigabe Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Sperren/Freigeben)", false, Some(0.0), Some(3.0), Some(1.0), "Sicherheit / Zwangsführung"),
    dpt!("2.004", "DPT_Ramp_Control", "Rampe Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Rampe)", false, Some(0.0), Some(3.0), Some(1.0), "Beleuchtung / Zwangsführung"),
    dpt!("2.005", "DPT_Alarm_Control", "Alarm Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Alarm)", false, Some(0.0), Some(3.0), Some(1.0), "Sicherheit / Zwangsführung"),
    dpt!("2.006", "DPT_BinaryValue_Control", "Binärwert Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Niedrig/Hoch)", false, Some(0.0), Some(3.0), Some(1.0), "Allgemein / Zwangsführung"),
    dpt!("2.007", "DPT_Step_Control", "Schritt Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Verringern/Erhöhen)", false, Some(0.0), Some(3.0), Some(1.0), "Allgemein / Zwangsführung"),
    dpt!("2.008", "DPT_Direction1_Control", "Richtung 1 Zwangsführung (Auf/Ab)", "", "2-Bit (Bit1=Vorrang, Bit0=Auf/Ab)", false, Some(0.0), Some(3.0), Some(1.0), "Sonnenschutz / Zwangsführung"),
    dpt!("2.009", "DPT_Direction2_Control", "Richtung 2 Zwangsführung (Öffnen/Schließen)", "", "2-Bit (Bit1=Vorrang, Bit0=Öffnen/Schließen)", false, Some(0.0), Some(3.0), Some(1.0), "Sonnenschutz / Zwangsführung"),
    dpt!("2.010", "DPT_Start_Control", "Start Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Stop/Start)", false, Some(0.0), Some(3.0), Some(1.0), "Allgemein / Zwangsführung"),
    dpt!("2.011", "DPT_State_Control", "Zustand Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Inaktiv/Aktiv)", false, Some(0.0), Some(3.0), Some(1.0), "Status / Zwangsführung"),
    dpt!("2.012", "DPT_Invert_Control", "Invertierung Zwangsführung", "", "2-Bit (Bit1=Vorrang, Bit0=Invertiert)", false, Some(0.0), Some(3.0), Some(1.0), "Logik / Zwangsführung"),

    // --- DPT 3: 4-Bit Controlled Step (2 subtypes) ---
    dpt!("3.007", "DPT_Control_Dimming", "Dimmen relativ (Schrittsteuerung)", "", "4-Bit (Richtung + 3-Bit Schrittcode)", false, Some(0.0), Some(15.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("3.008", "DPT_Control_Blinds", "Lamellenverstellung relativ", "", "4-Bit (Richtung + 3-Bit Schrittcode)", false, Some(0.0), Some(15.0), Some(1.0), "Sonnenschutz / Jalousie"),

    // --- DPT 4: 8-Bit Character (2 subtypes) ---
    dpt!("4.001", "DPT_Char_ASCII", "Zeichen (ASCII, 7-Bit)", "", "8-Bit ASCII-Zeichen", false, Some(0.0), Some(127.0), Some(1.0), "Text / Zeichen"),
    dpt!("4.002", "DPT_Char_8859_1", "Zeichen (ISO 8859-1)", "", "8-Bit ISO-8859-1-Zeichen", false, Some(0.0), Some(255.0), Some(1.0), "Text / Zeichen"),

    // --- DPT 5: 8-Bit Unsigned Integer (7 subtypes) ---
    dpt!("5.001", "DPT_Scaling", "Prozentwert (Helligkeit, Position)", "%", "8-Bit vorzeichenlos (0..100 %, Schritt 1 %)", false, Some(0.0), Some(100.0), Some(1.0), "Beleuchtung / Dimmwert"),
    dpt!("5.003", "DPT_Angle", "Winkelgrad (Lamellenwinkel)", "°", "8-Bit vorzeichenlos (0..360°)", false, Some(0.0), Some(360.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("5.004", "DPT_Percent_U8", "Prozentwert (0..255 %)", "%", "8-Bit vorzeichenlos (0..255 %)", false, Some(0.0), Some(255.0), Some(1.0), "Allgemein"),
    dpt!("5.005", "DPT_DecimalFactor", "Dezimalfaktor (0..255)", "", "8-Bit vorzeichenlos (0..255)", false, Some(0.0), Some(255.0), Some(1.0), "Allgemein"),
    dpt!("5.006", "DPT_Tariff", "Tarifnummer (0..254)", "", "8-Bit vorzeichenlos (0..254, 255=Reserviert)", false, Some(0.0), Some(254.0), Some(1.0), "Energie / Tarif"),
    dpt!("5.010", "DPT_Value_1_Ucount", "Zählimpulse (8-Bit)", "Impulse", "8-Bit vorzeichenlos (0..255)", false, Some(0.0), Some(255.0), Some(1.0), "Zähler"),
    dpt!("5.100", "DPT_FanStage", "Lüfterstufe (0..255)", "Stufe", "8-Bit vorzeichenlos (0..255)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Lüftung"),

    // --- DPT 6: 8-Bit Signed Integer / Status (3 subtypes) ---
    dpt!("6.001", "DPT_Percent_V8", "Prozentdifferenz (-128..127 %)", "%", "8-Bit vorzeichenbehaftet (-128..127 %)", false, Some(-128.0), Some(127.0), Some(1.0), "Klima"),
    dpt!("6.010", "DPT_Value_1_Count", "Zählimpulse mit Vorzeichen (8-Bit)", "Impulse", "8-Bit vorzeichenbehaftet (-128..127)", false, Some(-128.0), Some(127.0), Some(1.0), "Zähler"),
    dpt!("6.020", "DPT_Status_Mode3", "Status mit Modus (5 Bit + 3-Bit Modus)", "", "8-Bit Status/Modus (Bits A..E aktiv-low)", false, Some(0.0), Some(255.0), Some(1.0), "Status"),

    // --- DPT 7: 16-Bit Unsigned Integer (12 subtypes) ---
    dpt!("7.001", "DPT_Value_2_Ucount", "Zählimpulse (16-Bit)", "Impulse", "16-Bit vorzeichenlos (0..65535, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Zähler"),
    dpt!("7.002", "DPT_TimePeriodMsec", "Zeitspanne in Millisekunden", "ms", "16-Bit vorzeichenlos (0..65535 ms, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("7.003", "DPT_TimePeriod10MSec", "Zeitspanne in 10-Millisekunden-Schritten", "cs", "16-Bit vorzeichenlos (0..655350 ms, Schritt 10 ms)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("7.004", "DPT_TimePeriod100MSec", "Zeitspanne in 100-Millisekunden-Schritten", "ds", "16-Bit vorzeichenlos (0..6553500 ms, Schritt 100 ms)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("7.005", "DPT_TimePeriodSec", "Zeitspanne in Sekunden (Verfahrzeit / Laufzeit)", "s", "16-Bit vorzeichenlos (0..65535 s, Ganzzahl, Auflösung 1 s)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung / Fahrzeiten"),
    dpt!("7.006", "DPT_TimePeriodMin", "Zeitspanne in Minuten", "min", "16-Bit vorzeichenlos (0..65535 min, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("7.007", "DPT_TimePeriodHrs", "Zeitspanne in Stunden", "h", "16-Bit vorzeichenlos (0..65535 h, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("7.010", "DPT_PropDataType", "Property-Datentyp-Kennung", "", "16-Bit vorzeichenlos (0..65535)", false, Some(0.0), Some(65535.0), Some(1.0), "System"),
    dpt!("7.011", "DPT_Length_mm", "Länge in Millimetern", "mm", "16-Bit vorzeichenlos (0..65535 mm)", false, Some(0.0), Some(65535.0), Some(1.0), "Messung"),
    dpt!("7.012", "DPT_UElCurrentmA", "Elektrischer Strom in Milliampere", "mA", "16-Bit vorzeichenlos (0..65535 mA, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Energie / Messung"),
    dpt!("7.013", "DPT_Brightness", "Helligkeit (16-Bit Lux)", "Lux", "16-Bit vorzeichenlos (0..65535 Lux, Ganzzahl)", false, Some(0.0), Some(65535.0), Some(1.0), "Sensorik / Helligkeit"),
    dpt!("7.600", "DPT_Absolute_Colour_Temperature", "Farbtemperatur (Kelvin)", "K", "16-Bit vorzeichenlos (Kelvin, z.B. 2700..6500 K)", false, Some(0.0), Some(65535.0), Some(1.0), "Beleuchtung / Tunable White"),

    // --- DPT 8: 16-Bit Signed Integer (10 subtypes) ---
    dpt!("8.001", "DPT_Value_2_Count", "Zählwert mit Vorzeichen (16-Bit)", "Zähler", "16-Bit vorzeichenbehaftet (-32768..32767)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zähler"),
    dpt!("8.002", "DPT_DeltaTimeMsec", "Zeitdifferenz in Millisekunden", "ms", "16-Bit vorzeichenbehaftet (-32768..32767 ms)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.003", "DPT_DeltaTime10MSec", "Zeitdifferenz in 10-ms-Schritten", "cs", "16-Bit vorzeichenbehaftet (Schritt 10 ms)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.004", "DPT_DeltaTime100MSec", "Zeitdifferenz in 100-ms-Schritten", "ds", "16-Bit vorzeichenbehaftet (Schritt 100 ms)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.005", "DPT_DeltaTimeSec", "Zeitdifferenz in Sekunden", "s", "16-Bit vorzeichenbehaftet (-32768..32767 s, Ganzzahl)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.006", "DPT_DeltaTimeMin", "Zeitdifferenz in Minuten", "min", "16-Bit vorzeichenbehaftet (-32768..32767 min)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.007", "DPT_DeltaTimeHrs", "Zeitdifferenz in Stunden", "h", "16-Bit vorzeichenbehaftet (-32768..32767 h)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("8.010", "DPT_Percent_V16", "Prozentdifferenz hochauflösend (%)", "%", "16-Bit vorzeichenbehaftet (-327.68..327.67 %, 0.01 %)", true, Some(-327.68), Some(327.67), Some(0.01), "Allgemein"),
    dpt!("8.011", "DPT_Rotation_Angle", "Drehwinkel (°)", "°", "16-Bit vorzeichenbehaftet (-32768..32767 °)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Messung"),
    dpt!("8.012", "DPT_Length_m", "Länge in Metern (m)", "m", "16-Bit vorzeichenbehaftet (-32768..32767 m)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Messung"),

    // --- DPT 9: 16-Bit KNX 2-Byte Float (23 subtypes) ---
    dpt!("9.001", "DPT_Value_Temp", "Temperatur (°C)", "°C", "2-Byte KNX Gleitkomma (-273..+670760 °C, Auflösung 0.01 °C)", true, Some(-273.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("9.002", "DPT_Value_Tempd", "Temperaturdifferenz (Kelvin)", "K", "2-Byte KNX Gleitkomma (-670760..+670760 K)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("9.003", "DPT_Value_Tempa", "Temperaturänderungsrate (K/h)", "K/h", "2-Byte KNX Gleitkomma (-670760..+670760 K/h)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("9.004", "DPT_Value_Lux", "Beleuchtungsstärke (Lux)", "Lux", "2-Byte KNX Gleitkomma (0..670760 Lux)", true, Some(0.0), Some(670760.0), Some(1.0), "Sensorik / Helligkeit"),
    dpt!("9.005", "DPT_Value_Wsp", "Windgeschwindigkeit (m/s)", "m/s", "2-Byte KNX Gleitkomma (0..670760 m/s)", true, Some(0.0), Some(670760.0), Some(0.1), "Wetter / Wind"),
    dpt!("9.006", "DPT_Value_Pres", "Luftdruck (Pa)", "Pa", "2-Byte KNX Gleitkomma (0..670760 Pa)", true, Some(0.0), Some(670760.0), Some(1.0), "Wetter / Luftdruck"),
    dpt!("9.007", "DPT_Value_Humidity", "Relative Luftfeuchte (%)", "%", "2-Byte KNX Gleitkomma (0..100 %)", true, Some(0.0), Some(100.0), Some(0.5), "Klima / Feuchte"),
    dpt!("9.008", "DPT_Value_AirQuality", "Luftgüte / CO2 (ppm)", "ppm", "2-Byte KNX Gleitkomma (0..670760 ppm)", true, Some(0.0), Some(670760.0), Some(1.0), "Klima / Luftgüte"),
    dpt!("9.009", "DPT_Value_AirFlow", "Luftvolumenstrom (m³/h)", "m³/h", "2-Byte KNX Gleitkomma (-670760..+670760 m³/h)", true, Some(-670760.0), Some(670760.0), Some(1.0), "Klima / Lüftung"),
    dpt!("9.010", "DPT_Value_Time1", "Zeit (s, Gleitkomma)", "s", "2-Byte KNX Gleitkomma (-670760..+670760 s)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Zeitsteuerung"),
    dpt!("9.011", "DPT_Value_Time2", "Zeit (ms, Gleitkomma)", "ms", "2-Byte KNX Gleitkomma (-670760..+670760 ms)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Zeitsteuerung"),
    dpt!("9.020", "DPT_Value_Volt", "Spannung (mV)", "mV", "2-Byte KNX Gleitkomma (-670760..+670760 mV)", true, Some(-670760.0), Some(670760.0), Some(1.0), "Energie / Messung"),
    dpt!("9.021", "DPT_Value_Curr", "Strom (mA)", "mA", "2-Byte KNX Gleitkomma (-670760..+670760 mA)", true, Some(-670760.0), Some(670760.0), Some(1.0), "Energie / Messung"),
    dpt!("9.022", "DPT_PowerDensity", "Leistungsdichte / Globalstrahlung (W/m²)", "W/m²", "2-Byte KNX Gleitkomma (-670760..+670760 W/m²)", true, Some(-670760.0), Some(670760.0), Some(1.0), "Wetter / Solar"),
    dpt!("9.023", "DPT_KelvinPerPercent", "Kelvin pro Prozent (K/%)", "K/%", "2-Byte KNX Gleitkomma (-670760..+670760 K/%)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("9.024", "DPT_Power", "Leistung (kW)", "kW", "2-Byte KNX Gleitkomma (-670760..+670760 kW)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Energie / Leistung"),
    dpt!("9.025", "DPT_Value_Volume_Flow", "Volumenstrom (l/h)", "l/h", "2-Byte KNX Gleitkomma (-670760..+670760 l/h)", true, Some(-670760.0), Some(670760.0), Some(1.0), "Klima / Heizung"),
    dpt!("9.026", "DPT_Rain_Amount", "Regenmenge (l/m²)", "l/m²", "2-Byte KNX Gleitkomma (-671088.64..+670760.96 l/m²)", true, Some(-671088.64), Some(670760.96), Some(0.1), "Wetter / Regen"),
    dpt!("9.027", "DPT_Value_Temp_F", "Temperatur (°F)", "°F", "2-Byte KNX Gleitkomma (-459.6..+670760.96 °F)", true, Some(-459.6), Some(670760.96), Some(0.1), "Klima / Heizung"),
    dpt!("9.028", "DPT_Value_Wsp_kmh", "Windgeschwindigkeit (km/h)", "km/h", "2-Byte KNX Gleitkomma (0..670760.96 km/h)", true, Some(0.0), Some(670760.96), Some(0.1), "Wetter / Wind"),
    dpt!("9.029", "DPT_Value_Absolute_Humidity", "Absolute Luftfeuchte (g/m³)", "g/m³", "2-Byte KNX Gleitkomma (0..670760.96 g/m³)", true, Some(0.0), Some(670760.96), Some(0.1), "Klima / Feuchte"),
    dpt!("9.030", "DPT_Concentration_µgm3", "Konzentration (µg/m³)", "µg/m³", "2-Byte KNX Gleitkomma (0..670760.96 µg/m³)", true, Some(0.0), Some(670760.96), Some(0.1), "Klima / Luftgüte"),
    dpt!("9.031", "DPT_Coefficient", "Koeffizient", "", "2-Byte KNX Gleitkomma (0..670760.96)", true, Some(0.0), Some(670760.96), Some(0.1), "Allgemein"),

    // --- DPT 10 / 11: Uhrzeit & Datum ---
    dpt!("10.001", "DPT_TimeOfDay", "Uhrzeit (Wochentag + HH:MM:SS)", "", "3-Byte Uhrzeit (Tag 0..7, HH:MM:SS)", false, None, None, None, "Zeitsteuerung"),
    dpt!("11.001", "DPT_Date", "Datum (TT.MM.JJJJ)", "", "3-Byte Datum (Tag 1..31, Monat 1..12, Jahr 0..99)", false, None, None, None, "Zeitsteuerung"),

    // --- DPT 12: 32-Bit Unsigned Integer (6 subtypes) ---
    dpt!("12.001", "DPT_Value_4_Ucount", "Zählimpulse (32-Bit)", "Impulse", "32-Bit vorzeichenlos (0..4294967295)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Zähler"),
    dpt!("12.100", "DPT_LongTimePeriod_Sec", "Langzeitspanne (s)", "s", "32-Bit vorzeichenlos (s)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Zeitsteuerung"),
    dpt!("12.101", "DPT_LongTimePeriod_Min", "Langzeitspanne (min)", "min", "32-Bit vorzeichenlos (min)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Zeitsteuerung"),
    dpt!("12.102", "DPT_LongTimePeriod_Hrs", "Langzeitspanne (h)", "h", "32-Bit vorzeichenlos (h)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Zeitsteuerung"),
    dpt!("12.1200", "DPT_VolumeLiquid_Litre", "Flüssigkeitsvolumen (l)", "l", "32-Bit vorzeichenlos (l)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Energie / Zähler"),
    dpt!("12.1201", "DPT_Volume_m3", "Volumen (m³)", "m³", "32-Bit vorzeichenlos (m³)", false, Some(0.0), Some(4294967295.0), Some(1.0), "Energie / Zähler"),

    // --- DPT 13: 32-Bit Signed Integer (12 subtypes) ---
    dpt!("13.001", "DPT_Value_4_Count", "Zählwert mit Vorzeichen (32-Bit)", "Impulse", "32-Bit vorzeichenbehaftet", false, None, None, Some(1.0), "Zähler"),
    dpt!("13.002", "DPT_FlowRate_m3/h", "Durchflussrate (m³/h)", "m³/h", "32-Bit vorzeichenbehaftet (m³/h)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.010", "DPT_ActiveEnergy", "Wirkenergie (Wh)", "Wh", "32-Bit vorzeichenbehaftet (-2.1 Mrd .. +2.1 Mrd Wh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.011", "DPT_ApparantEnergy", "Scheinenergie (VAh)", "VAh", "32-Bit vorzeichenbehaftet (VAh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.012", "DPT_ReactiveEnergy", "Blindenergie (VARh)", "VARh", "32-Bit vorzeichenbehaftet (VARh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.013", "DPT_ActiveEnergy_kWh", "Wirkenergie (kWh)", "kWh", "32-Bit vorzeichenbehaftet (kWh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.014", "DPT_ApparantEnergy_kVAh", "Scheinenergie (kVAh)", "kVAh", "32-Bit vorzeichenbehaftet (kVAh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.015", "DPT_ReactiveEnergy_kVARh", "Blindenergie (kVARh)", "kVARh", "32-Bit vorzeichenbehaftet (kVARh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.016", "DPT_ActiveEnergy_MWh", "Wirkenergie (MWh)", "MWh", "32-Bit vorzeichenbehaftet (MWh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.100", "DPT_LongDeltaTimeSec", "Langzeitdifferenz (s)", "s", "32-Bit vorzeichenbehaftet (s)", false, None, None, Some(1.0), "Zeitsteuerung"),
    dpt!("13.1200", "DPT_DeltaVolumeLiquid_Litre", "Volumendifferenz Flüssigkeit (l)", "l", "32-Bit vorzeichenbehaftet (l)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("13.1201", "DPT_DeltaVolume_m3", "Volumendifferenz (m³)", "m³", "32-Bit vorzeichenbehaftet (m³)", false, None, None, Some(1.0), "Energie / Zähler"),

    // --- DPT 14: 32-Bit IEEE 754 Float (83 subtypes) ---
    dpt!("14.000", "DPT_Value_Acceleration", "Beschleunigung (m/s²)", "m/s²", "4-Byte IEEE Gleitkomma (m/s²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.001", "DPT_Value_Acceleration_Angular", "Winkelbeschleunigung (rad/s²)", "rad/s²", "4-Byte IEEE Gleitkomma (rad/s²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.002", "DPT_Value_Activation_Energy", "Aktivierungsenergie (J/mol)", "J/mol", "4-Byte IEEE Gleitkomma (J/mol)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.003", "DPT_Value_Activity", "Aktivität (1/s)", "1/s", "4-Byte IEEE Gleitkomma (1/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.004", "DPT_Value_Mol", "Stoffmenge (mol)", "mol", "4-Byte IEEE Gleitkomma (mol)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.005", "DPT_Value_Amplitude", "Amplitude", "", "4-Byte IEEE Gleitkomma", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.006", "DPT_Value_AngleRad", "Winkel (rad)", "rad", "4-Byte IEEE Gleitkomma (rad)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.007", "DPT_Value_AngleDeg", "Winkel (°)", "°", "4-Byte IEEE Gleitkomma (°)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.008", "DPT_Value_Angular_Momentum", "Drehimpuls (Js)", "Js", "4-Byte IEEE Gleitkomma (Js)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.009", "DPT_Value_Angular_Velocity", "Winkelgeschwindigkeit (rad/s)", "rad/s", "4-Byte IEEE Gleitkomma (rad/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.010", "DPT_Value_Area", "Fläche (m²)", "m²", "4-Byte IEEE Gleitkomma (m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.011", "DPT_Value_Capacitance", "Kapazität (F)", "F", "4-Byte IEEE Gleitkomma (F)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.012", "DPT_Value_Charge_DensitySurface", "Flächenladungsdichte (C/m²)", "C/m²", "4-Byte IEEE Gleitkomma (C/m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.013", "DPT_Value_Charge_DensityVolume", "Raumladungsdichte (C/m³)", "C/m³", "4-Byte IEEE Gleitkomma (C/m³)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.014", "DPT_Value_Compressibility", "Kompressibilität (m²/N)", "m²/N", "4-Byte IEEE Gleitkomma (m²/N)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.015", "DPT_Value_Conductance", "Leitwert (S)", "S", "4-Byte IEEE Gleitkomma (S)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.016", "DPT_Value_Electrical_Conductivity", "Elektrische Leitfähigkeit (S/m)", "S/m", "4-Byte IEEE Gleitkomma (S/m)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.017", "DPT_Value_Density", "Dichte (kg/m³)", "kg/m³", "4-Byte IEEE Gleitkomma (kg/m³)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.018", "DPT_Value_Electric_Charge", "Elektrische Ladung (C)", "C", "4-Byte IEEE Gleitkomma (C)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.019", "DPT_Value_Electric_Current", "Elektrischer Strom (A)", "A", "4-Byte IEEE Gleitkomma (A)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.020", "DPT_Value_Electric_CurrentDensity", "Stromdichte (A/m²)", "A/m²", "4-Byte IEEE Gleitkomma (A/m²)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.021", "DPT_Value_Electric_DipoleMoment", "Elektrisches Dipolmoment (Cm)", "Cm", "4-Byte IEEE Gleitkomma (Cm)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.022", "DPT_Value_Electric_Displacement", "Elektrische Verschiebung (C/m²)", "C/m²", "4-Byte IEEE Gleitkomma (C/m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.023", "DPT_Value_Electric_FieldStrength", "Elektrische Feldstärke (V/m)", "V/m", "4-Byte IEEE Gleitkomma (V/m)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.024", "DPT_Value_Electric_Flux", "Elektrischer Fluss (C)", "C", "4-Byte IEEE Gleitkomma (C)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.025", "DPT_Value_Electric_FluxDensity", "Elektrische Flussdichte (C/m²)", "C/m²", "4-Byte IEEE Gleitkomma (C/m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.026", "DPT_Value_Electric_Polarization", "Elektrische Polarisation (C/m²)", "C/m²", "4-Byte IEEE Gleitkomma (C/m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.027", "DPT_Value_Electric_Potential", "Elektrische Spannung (V)", "V", "4-Byte IEEE Gleitkomma (V)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.028", "DPT_Value_Electric_PotentialDifference", "Potenzialdifferenz (V)", "V", "4-Byte IEEE Gleitkomma (V)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.029", "DPT_Value_ElectromagneticMoment", "Elektromagnetisches Moment (Am²)", "Am²", "4-Byte IEEE Gleitkomma (Am²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.030", "DPT_Value_Electromotive_Force", "Elektromotorische Kraft (V)", "V", "4-Byte IEEE Gleitkomma (V)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.031", "DPT_Value_Energy", "Energie (J)", "J", "4-Byte IEEE Gleitkomma (J)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.032", "DPT_Value_Force", "Kraft (N)", "N", "4-Byte IEEE Gleitkomma (N)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.033", "DPT_Value_Frequency", "Frequenz (Hz)", "Hz", "4-Byte IEEE Gleitkomma (Hz)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.034", "DPT_Value_Angular_Frequency", "Kreisfrequenz (rad/s)", "rad/s", "4-Byte IEEE Gleitkomma (rad/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.035", "DPT_Value_Heat_Capacity", "Wärmekapazität (J/K)", "J/K", "4-Byte IEEE Gleitkomma (J/K)", true, None, None, Some(0.01), "Klima / Heizung"),
    dpt!("14.036", "DPT_Value_Heat_FlowRate", "Wärmestrom (W)", "W", "4-Byte IEEE Gleitkomma (W)", true, None, None, Some(0.01), "Klima / Heizung"),
    dpt!("14.037", "DPT_Value_Heat_Quantity", "Wärmemenge (J)", "J", "4-Byte IEEE Gleitkomma (J)", true, None, None, Some(0.01), "Klima / Heizung"),
    dpt!("14.038", "DPT_Value_Impedance", "Impedanz (Ω)", "Ω", "4-Byte IEEE Gleitkomma (Ω)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.039", "DPT_Value_Length", "Länge (m)", "m", "4-Byte IEEE Gleitkomma (m)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.040", "DPT_Value_Light_Quantity", "Lichtmenge (J)", "J", "4-Byte IEEE Gleitkomma (J)", true, None, None, Some(0.01), "Beleuchtung"),
    dpt!("14.041", "DPT_Value_Luminance", "Leuchtdichte (cd/m²)", "cd/m²", "4-Byte IEEE Gleitkomma (cd/m²)", true, None, None, Some(0.01), "Beleuchtung"),
    dpt!("14.042", "DPT_Value_Luminous_Flux", "Lichtstrom (lm)", "lm", "4-Byte IEEE Gleitkomma (lm)", true, None, None, Some(0.01), "Beleuchtung"),
    dpt!("14.043", "DPT_Value_Luminous_Intensity", "Lichtstärke (cd)", "cd", "4-Byte IEEE Gleitkomma (cd)", true, None, None, Some(0.01), "Beleuchtung"),
    dpt!("14.044", "DPT_Value_Magnetic_FieldStrength", "Magnetische Feldstärke (A/m)", "A/m", "4-Byte IEEE Gleitkomma (A/m)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.045", "DPT_Value_Magnetic_Flux", "Magnetischer Fluss (Wb)", "Wb", "4-Byte IEEE Gleitkomma (Wb)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.046", "DPT_Value_Magnetic_FluxDensity", "Magnetische Flussdichte (T)", "T", "4-Byte IEEE Gleitkomma (T)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.047", "DPT_Value_Magnetic_Moment", "Magnetisches Moment (Am²)", "Am²", "4-Byte IEEE Gleitkomma (Am²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.048", "DPT_Value_Magnetic_Polarization", "Magnetische Polarisation (T)", "T", "4-Byte IEEE Gleitkomma (T)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.049", "DPT_Value_Magnetization", "Magnetisierung (A/m)", "A/m", "4-Byte IEEE Gleitkomma (A/m)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.050", "DPT_Value_MagnetomotiveForce", "Magnetische Durchflutung (A)", "A", "4-Byte IEEE Gleitkomma (A)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.051", "DPT_Value_Mass", "Masse (kg)", "kg", "4-Byte IEEE Gleitkomma (kg)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.052", "DPT_Value_MassFlux", "Massenstrom (kg/s)", "kg/s", "4-Byte IEEE Gleitkomma (kg/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.053", "DPT_Value_Momentum", "Impuls (N/s)", "N/s", "4-Byte IEEE Gleitkomma (N/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.054", "DPT_Value_Phase_AngleRad", "Phasenwinkel (rad)", "rad", "4-Byte IEEE Gleitkomma (rad)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.055", "DPT_Value_Phase_AngleDeg", "Phasenwinkel (°)", "°", "4-Byte IEEE Gleitkomma (°)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.056", "DPT_Value_Power", "Elektrische Leistung (W)", "W", "4-Byte IEEE Gleitkomma (W)", true, None, None, Some(0.1), "Energie / Leistung"),
    dpt!("14.057", "DPT_Value_Power_Factor", "Leistungsfaktor (cos Φ)", "cos Φ", "4-Byte IEEE Gleitkomma (cos Φ)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.058", "DPT_Value_Pressure", "Druck (Pa)", "Pa", "4-Byte IEEE Gleitkomma (Pa)", true, None, None, Some(0.1), "Physik / Messung"),
    dpt!("14.059", "DPT_Value_Reactance", "Blindwiderstand (Ω)", "Ω", "4-Byte IEEE Gleitkomma (Ω)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.060", "DPT_Value_Resistance", "Widerstand (Ω)", "Ω", "4-Byte IEEE Gleitkomma (Ω)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.061", "DPT_Value_Resistivity", "Spezifischer Widerstand (Ωm)", "Ωm", "4-Byte IEEE Gleitkomma (Ωm)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.062", "DPT_Value_SelfInductance", "Induktivität (H)", "H", "4-Byte IEEE Gleitkomma (H)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.063", "DPT_Value_SolidAngle", "Raumwinkel (sr)", "sr", "4-Byte IEEE Gleitkomma (sr)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.064", "DPT_Value_Sound_Intensity", "Schallintensität (W/m²)", "W/m²", "4-Byte IEEE Gleitkomma (W/m²)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.065", "DPT_Value_Speed", "Geschwindigkeit (m/s)", "m/s", "4-Byte IEEE Gleitkomma (m/s)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.066", "DPT_Value_Stress", "Mechanische Spannung (Pa)", "Pa", "4-Byte IEEE Gleitkomma (Pa)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.067", "DPT_Value_Surface_Tension", "Oberflächenspannung (N/m)", "N/m", "4-Byte IEEE Gleitkomma (N/m)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.068", "DPT_Value_Common_Temperature", "Temperatur (°C, IEEE-Float)", "°C", "4-Byte IEEE Gleitkomma (°C)", true, None, None, Some(0.1), "Klima / Heizung"),
    dpt!("14.069", "DPT_Value_Absolute_Temperature", "Absolute Temperatur (K)", "K", "4-Byte IEEE Gleitkomma (K)", true, None, None, Some(0.1), "Klima / Heizung"),
    dpt!("14.070", "DPT_Value_TemperatureDifference", "Temperaturdifferenz (K, IEEE-Float)", "K", "4-Byte IEEE Gleitkomma (K)", true, None, None, Some(0.1), "Klima / Heizung"),
    dpt!("14.071", "DPT_Value_Thermal_Capacity", "Wärmekapazität (J/K)", "J/K", "4-Byte IEEE Gleitkomma (J/K)", true, None, None, Some(0.01), "Klima / Heizung"),
    dpt!("14.072", "DPT_Value_Thermal_Conductivity", "Wärmeleitfähigkeit (W/mK)", "W/mK", "4-Byte IEEE Gleitkomma (W/mK)", true, None, None, Some(0.01), "Klima / Heizung"),
    dpt!("14.073", "DPT_Value_ThermoelectricPower", "Thermokraft (V/K)", "V/K", "4-Byte IEEE Gleitkomma (V/K)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.074", "DPT_Value_Time", "Zeit (s, IEEE-Float)", "s", "4-Byte IEEE Gleitkomma (s)", true, None, None, Some(0.01), "Zeitsteuerung"),
    dpt!("14.075", "DPT_Value_Torque", "Drehmoment (Nm)", "Nm", "4-Byte IEEE Gleitkomma (Nm)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.076", "DPT_Value_Volume", "Volumen (m³)", "m³", "4-Byte IEEE Gleitkomma (m³)", true, None, None, Some(0.01), "Messung"),
    dpt!("14.077", "DPT_Value_Volume_Flux", "Volumenstrom (m³/s)", "m³/s", "4-Byte IEEE Gleitkomma (m³/s)", true, None, None, Some(0.01), "Messung"),
    dpt!("14.078", "DPT_Value_Weight", "Gewichtskraft (N)", "N", "4-Byte IEEE Gleitkomma (N)", true, None, None, Some(0.01), "Physik / Messung"),
    dpt!("14.079", "DPT_Value_Work", "Arbeit / Energie (J)", "J", "4-Byte IEEE Gleitkomma (J)", true, None, None, Some(0.01), "Energie / Messung"),
    dpt!("14.080", "DPT_Value_ApparentPower", "Scheinleistung (VA)", "VA", "4-Byte IEEE Gleitkomma (VA)", true, None, None, Some(0.1), "Energie / Leistung"),
    dpt!("14.1200", "DPT_Volume_Flux_Meter", "Volumenstrom Zähler (m³/h)", "m³/h", "4-Byte IEEE Gleitkomma (m³/h)", true, Some(-670760.0), Some(670760.0), Some(0.01), "Energie / Zähler"),
    dpt!("14.1201", "DPT_Volume_Flux_ls", "Volumenstrom Zähler (l/s)", "l/s", "4-Byte IEEE Gleitkomma (l/s)", true, Some(-670760.0), Some(670760.0), Some(0.01), "Energie / Zähler"),

    // --- DPT 15: Zutrittskontrolle ---
    dpt!("15.000", "DPT_Access_Data", "Zutrittskontrolle (6-stelliger Code + Flags)", "", "4-Byte (6x BCD + Fehler/Berechtigung/Richtung/Index)", false, None, None, None, "Sicherheit / Zutritt"),

    // --- DPT 16: 14-Byte Zeichenketten ---
    dpt!("16.000", "DPT_String_ASCII", "Zeichenkette (ASCII, 14 Byte)", "", "14-Byte ASCII-Zeichenkette (NUL-terminiert)", false, None, None, None, "Text / Zeichen"),
    dpt!("16.001", "DPT_String_8859_1", "Zeichenkette (ISO 8859-1, 14 Byte)", "", "14-Byte ISO-8859-1-Zeichenkette (NUL-terminiert)", false, None, None, None, "Text / Zeichen"),

    // --- DPT 17 / 18: Szenen ---
    dpt!("17.001", "DPT_SceneNumber", "Szenennummer (0..63)", "", "8-Bit vorzeichenlos (0..63)", false, Some(0.0), Some(63.0), Some(1.0), "Szenen"),
    dpt!("18.001", "DPT_SceneControl", "Szenensteuerung (Abrufen / Lernen)", "", "8-Bit (Bit 7: 0=Abrufen/1=Lernen, Bits 0..5: Szene 1..64)", false, Some(1.0), Some(64.0), Some(1.0), "Szenen"),

    // --- DPT 19: Datum & Uhrzeit ---
    dpt!("19.001", "DPT_DateTime", "Datum und Uhrzeit (8 Byte)", "", "8-Byte Datum/Uhrzeit + Qualitätsflags", false, None, None, None, "Zeitsteuerung"),

    // --- DPT 20: 8-Bit Aufzählungen (68 subtypes) ---
    dpt!("20.001", "DPT_SCLOMode", "SCLO-Betriebsart", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "System"),
    dpt!("20.002", "DPT_BuildingMode", "Gebäudemodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.003", "DPT_OccMode", "Präsenzmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.004", "DPT_Priority", "Priorität", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "System"),
    dpt!("20.005", "DPT_LightApplicationMode", "Licht-Anwendungsmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Beleuchtung"),
    dpt!("20.006", "DPT_ApplicationArea", "Anwendungsbereich", "", "8-Bit Aufzählung", false, Some(0.0), Some(50.0), Some(1.0), "System"),
    dpt!("20.007", "DPT_AlarmClassType", "Alarmklasse", "", "8-Bit Aufzählung (1..3)", false, Some(1.0), Some(3.0), Some(1.0), "Sicherheit / Alarm"),
    dpt!("20.008", "DPT_PSUMode", "Spannungsversorgungs-Modus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "System"),
    dpt!("20.011", "DPT_ErrorClass_System", "System-Fehlerklasse", "", "8-Bit Aufzählung (0..18)", false, Some(0.0), Some(18.0), Some(1.0), "Diagnose / Fehler"),
    dpt!("20.012", "DPT_ErrorClass_HVAC", "HLK-Fehlerklasse", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Klima / Diagnose"),
    dpt!("20.013", "DPT_Time_Delay", "Zeitverzögerung (Stufen)", "", "8-Bit Aufzählung (0..25)", false, Some(0.0), Some(25.0), Some(1.0), "Zeitsteuerung"),
    dpt!("20.014", "DPT_Beaufort_Wind_Force_Scale", "Beaufort-Windstärke (0..12)", "", "8-Bit Aufzählung (0..12)", false, Some(0.0), Some(12.0), Some(1.0), "Wetter / Wind"),
    dpt!("20.017", "DPT_SensorSelect", "Sensor-Betriebsart", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Sensorik"),
    dpt!("20.020", "DPT_ActuatorConnectType", "Aktor-Anschlusstyp", "", "8-Bit Aufzählung (1..2)", false, Some(1.0), Some(2.0), Some(1.0), "Klima"),
    dpt!("20.021", "DPT_Cloud_Cover", "Bewölkungsgrad", "", "8-Bit Aufzählung (0..9, 255)", false, Some(0.0), Some(255.0), Some(1.0), "Wetter"),
    dpt!("20.022", "DPT_PowerReturnMode", "Verhalten bei Spannungswiederkehr", "", "8-Bit Aufzählung (0..2, 255)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("20.100", "DPT_FuelType", "Brennstoffart", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.101", "DPT_BurnerType", "Brennertyp", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.102", "DPT_HVACMode", "HVAC Betriebsmodus (0=Auto, 1=Komfort, 2=Standby, 3=Economy, 4=Schutz)", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.103", "DPT_DHWMode", "Warmwasser-Betriebsmodus", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.104", "DPT_LoadPriority", "Lastpriorität", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Lastmanagement"),
    dpt!("20.105", "DPT_HVACContrMode", "HVAC Regelmodus", "", "8-Bit Aufzählung (0..20)", false, Some(0.0), Some(20.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.106", "DPT_HVACEmergMode", "HVAC Notbetriebsmodus", "", "8-Bit Aufzählung (0..5)", false, Some(0.0), Some(5.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.107", "DPT_ChangeoverMode", "Umschaltmodus Heizen/Kühlen", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.108", "DPT_ValveMode", "Ventilmodus", "", "8-Bit Aufzählung (1..5)", false, Some(1.0), Some(5.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.109", "DPT_DamperMode", "Luftklappenmodus", "", "8-Bit Aufzählung (1..4)", false, Some(1.0), Some(4.0), Some(1.0), "Klima / Lüftung"),
    dpt!("20.110", "DPT_HeaterMode", "Heizungsmodus", "", "8-Bit Aufzählung (1..3)", false, Some(1.0), Some(3.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.111", "DPT_FanMode", "Lüftermodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Lüftung"),
    dpt!("20.112", "DPT_MasterSlaveMode", "Master-/Slave-Modus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.113", "DPT_StatusRoomSetp", "Raumsollwert-Status", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("20.114", "DPT_Metering_DeviceType", "Zähler-Gerätetyp", "", "8-Bit Aufzählung (0..41, 255)", false, Some(0.0), Some(255.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.115", "DPT_HumDehumMode", "Be-/Entfeuchtungsmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima / Feuchte"),
    dpt!("20.116", "DPT_EnableHCStage", "Freigabe Heiz-/Kühlstufe", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Klima / Heizung"),
    dpt!("20.120", "DPT_ADAType", "Luftklappen-Aktortyp", "", "8-Bit Aufzählung (1..2)", false, Some(1.0), Some(2.0), Some(1.0), "Klima / Lüftung"),
    dpt!("20.121", "DPT_BackupMode", "Backup-Modus", "", "8-Bit Aufzählung (0..1)", false, Some(0.0), Some(1.0), Some(1.0), "Klima"),
    dpt!("20.122", "DPT_StartSynchronization", "Startsynchronisation", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Klima"),
    dpt!("20.600", "DPT_Behaviour_Lock_Unlock", "Verhalten bei Sperren/Entsperren", "", "8-Bit Aufzählung (0..6)", false, Some(0.0), Some(6.0), Some(1.0), "Beleuchtung"),
    dpt!("20.601", "DPT_Behaviour_Bus_Power_Up_Down", "Verhalten bei Busspannung Ein/Aus", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Beleuchtung"),
    dpt!("20.602", "DPT_DALI_Fade_Time", "DALI Überblendzeit", "", "8-Bit Aufzählung (0..15)", false, Some(0.0), Some(15.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("20.603", "DPT_BlinkingMode", "Blinkmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Beleuchtung"),
    dpt!("20.604", "DPT_LightControlMode", "Lichtregelungsmodus", "", "8-Bit Aufzählung (0..1)", false, Some(0.0), Some(1.0), Some(1.0), "Beleuchtung"),
    dpt!("20.605", "DPT_SwitchPBModel", "Taster-Schaltmodell", "", "8-Bit Aufzählung (1..2)", false, Some(1.0), Some(2.0), Some(1.0), "Beleuchtung"),
    dpt!("20.606", "DPT_PBAction", "Taster-Aktion", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Beleuchtung"),
    dpt!("20.607", "DPT_DimmPBModel", "Taster-Dimmmodell", "", "8-Bit Aufzählung (1..4)", false, Some(1.0), Some(4.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("20.608", "DPT_SwitchOnMode", "Einschaltmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Beleuchtung"),
    dpt!("20.609", "DPT_LoadTypeSet", "Eingestellte Lastart", "", "8-Bit Aufzählung (0..8, 255)", false, Some(0.0), Some(255.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("20.610", "DPT_LoadTypeDetected", "Erkannte Lastart", "", "8-Bit Aufzählung (0..8, 255)", false, Some(0.0), Some(255.0), Some(1.0), "Beleuchtung / Dimmen"),
    dpt!("20.611", "DPT_Converter_Test_Control", "DALI Notlicht-Teststeuerung", "", "8-Bit Aufzählung (1..6)", false, Some(1.0), Some(6.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("20.612", "DPT_Converter_Control", "DALI Notlicht-Steuerung", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("20.613", "DPT_Converter_Data_Request", "DALI Notlicht-Datenabfrage", "", "8-Bit Aufzählung (0..8)", false, Some(0.0), Some(8.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("20.801", "DPT_SABExceptBehaviour", "Jalousie Ausnahme-Verhalten", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("20.802", "DPT_SABBehaviour_Lock_Unlock", "Jalousie Verhalten bei Sperren/Entsperren", "", "8-Bit Aufzählung (0..6)", false, Some(0.0), Some(6.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("20.803", "DPT_SSSBMode", "Rollladen-/Jalousie-Tastermodus", "", "8-Bit Aufzählung (1..4)", false, Some(1.0), Some(4.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("20.804", "DPT_BlindsControlMode", "Jalousie-Steuerungsmodus", "", "8-Bit Aufzählung (0..1)", false, Some(0.0), Some(1.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("20.1000", "DPT_CommMode", "cEMI Kommunikationsmodus", "", "8-Bit Aufzählung (0..6, 255)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("20.1001", "DPT_AddInfoTypes", "cEMI Zusatzinformationstyp", "", "8-Bit Aufzählung (1..7)", false, Some(1.0), Some(7.0), Some(1.0), "System"),
    dpt!("20.1002", "DPT_RF_ModeSelect", "RF Kommunikationsmodus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "System / RF"),
    dpt!("20.1003", "DPT_RF_FilterSelect", "RF Filtermodus", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "System / RF"),
    dpt!("20.1004", "DPT_Medium", "KNX Übertragungsmedium", "", "8-Bit Aufzählung (0,1,2,5)", false, Some(0.0), Some(5.0), Some(1.0), "System"),
    dpt!("20.1005", "DPT_PB_Function", "Taster-Funktion (E-Mode)", "", "8-Bit Aufzählung (1..55)", false, Some(1.0), Some(55.0), Some(1.0), "System"),
    dpt!("20.1200", "DPT_MBus_BreakerValve_State", "M-Bus Schalter-/Ventilzustand", "", "8-Bit Aufzählung (0..2, 255)", false, Some(0.0), Some(255.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1202", "DPT_Gas_Measurement_Condition", "Gas-Messbedingung", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1203", "DPT_Breaker_Status", "Leistungsschalter-Status", "", "8-Bit Aufzählung (0..6)", false, Some(0.0), Some(6.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1204", "DPT_Euridis_Communication_Interface_Status", "Euridis-Schnittstellenstatus", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1205", "DPT_PLC_Status", "PLC-Status", "", "8-Bit Aufzählung (0..2)", false, Some(0.0), Some(2.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1206", "DPT_Peak_Event_Notice", "Lastspitzen-Vorankündigung", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1207", "DPT_Peak_Event", "Lastspitzen-Ereignis", "", "8-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1208", "DPT_TIC_Type", "TIC-Protokolltyp", "", "8-Bit Aufzählung (0..1)", false, Some(0.0), Some(1.0), Some(1.0), "Energie / Zähler"),
    dpt!("20.1209", "DPT_Type_TIC_Channel", "TIC-Kanaltyp", "", "8-Bit Aufzählung (0..4)", false, Some(0.0), Some(4.0), Some(1.0), "Energie / Zähler"),

    // --- DPT 21: 8-Bit Bitset (17 subtypes) ---
    dpt!("21.001", "DPT_StatusGen", "Allgemeiner Status (Z8)", "", "8-Bit Bitfeld (OutOfService, Fehler, Überschrieben, Alarm)", false, Some(0.0), Some(255.0), Some(1.0), "Status"),
    dpt!("21.002", "DPT_Device_Control", "Gerätesteuerung", "", "8-Bit Bitfeld (Verify, Eigene IA, App gestoppt)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("21.100", "DPT_ForceSign", "Zwangsanforderung Heizen", "", "8-Bit Bitfeld (Bits 0..7)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Heizung"),
    dpt!("21.101", "DPT_ForceSignCool", "Zwangsanforderung Kühlen", "", "8-Bit Bitfeld (Bit 0)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Kühlung"),
    dpt!("21.102", "DPT_StatusRHC", "Raumheizungsregler-Status", "", "8-Bit Bitfeld (Bits 0..7)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Heizung"),
    dpt!("21.103", "DPT_StatusSDHWC", "Solar-Warmwasserregler-Status", "", "8-Bit Bitfeld (Bits 0..2)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Heizung"),
    dpt!("21.104", "DPT_FuelTypeSet", "Brennstoffart Bitfeld", "", "8-Bit Bitfeld (Festbrennstoff, Gas, Öl)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Heizung"),
    dpt!("21.105", "DPT_StatusRCC", "Raumkühlungsregler-Status", "", "8-Bit Bitfeld (Bit 0: Fehler)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Kühlung"),
    dpt!("21.106", "DPT_StatusAHU", "Lüftungsregler-Status", "", "8-Bit Bitfeld (Kühlen, Heizen, Lüfter, Fehler)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Lüftung"),
    dpt!("21.107", "DPT_CombinedStatus_RTSM", "Kombinierter RTSM-Status", "", "8-Bit Bitfeld (Bits 0..4)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("21.601", "DPT_LightActuatorErrorInfo", "Beleuchtungsaktor-Fehlerinfo", "", "8-Bit Bitfeld (Bits 0..6)", false, Some(0.0), Some(255.0), Some(1.0), "Beleuchtung / Diagnose"),
    dpt!("21.1000", "DPT_RF_ModeInfo", "RF-Kommunikationsmodi Info", "", "8-Bit Bitfeld (BiBat Slave/Master, Asynchron)", false, Some(0.0), Some(255.0), Some(1.0), "System / RF"),
    dpt!("21.1001", "DPT_RF_FilterInfo", "RF-Filtermodi Info", "", "8-Bit Bitfeld (DoA, KNX SN)", false, Some(0.0), Some(255.0), Some(1.0), "System / RF"),
    dpt!("21.1002", "DPT_Security_Report", "Sicherheitsbericht (Data Secure)", "", "8-Bit Bitfeld (Bit 0: Sicherheitsfehler)", false, Some(0.0), Some(255.0), Some(1.0), "Sicherheit"),
    dpt!("21.1010", "DPT_Channel_Activation_8", "Kanalaktivierung (8 Kanäle)", "", "8-Bit Bitfeld (Bit 0..7 = Kanal 1..8)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("21.1200", "DPT_VirtualDryContact", "Virtuelle potentialfreie Kontakte (8x)", "", "8-Bit Bitfeld (Bit 0..7 = Kontakt 1..8)", false, Some(0.0), Some(255.0), Some(1.0), "Energie / Zähler"),
    dpt!("21.1201", "DPT_Phases_Status", "Phasenstatus (L1..L3)", "", "8-Bit Bitfeld (Bits 0..2 = Phase 1..3)", false, Some(0.0), Some(255.0), Some(1.0), "Energie / Messung"),

    // --- DPT 22: 16-Bit Bitset (6 subtypes) ---
    dpt!("22.100", "DPT_StatusDHWC", "Warmwasserregler-Status (16-Bit)", "", "16-Bit Bitfeld", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Heizung"),
    dpt!("22.101", "DPT_StatusRHCC", "Raumheiz-/-kühlregler-Status (16-Bit)", "", "16-Bit Bitfeld", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Heizung"),
    dpt!("22.102", "DPT_CombinedStatus_HVA", "Kombinierter Ventilaktor-Status (16-Bit)", "", "16-Bit Bitfeld", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Heizung"),
    dpt!("22.103", "DPT_CombinedStatus_RTC", "Kombinierter Raumtemperaturregler-Status", "", "16-Bit Bitfeld", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Heizung"),
    dpt!("22.1000", "DPT_Media", "KNX Übertragungsmedien (Bitfeld)", "", "16-Bit Bitfeld (KNX IP, RF, PL110, TP1)", false, Some(0.0), Some(65535.0), Some(1.0), "System"),
    dpt!("22.1010", "DPT_Channel_Activation_16", "Kanalaktivierung (16 Kanäle)", "", "16-Bit Bitfeld (Bit 0..15 = Kanal 1..16)", false, Some(0.0), Some(65535.0), Some(1.0), "System"),

    // --- DPT 23: 2-Bit Aufzählung (4 subtypes) ---
    dpt!("23.001", "DPT_OnOffAction", "Ein-/Aus-Aktion", "", "2-Bit Aufzählung (0=Aus, 1=Ein, 2=Aus/Ein, 3=Ein/Aus)", false, Some(0.0), Some(3.0), Some(1.0), "Beleuchtung / Schalten"),
    dpt!("23.002", "DPT_Alarm_Reaction", "Alarmreaktion", "", "2-Bit Aufzählung (0=Kein Alarm, 1=Auf, 2=Ab)", false, Some(0.0), Some(2.0), Some(1.0), "Sonnenschutz / Sicherheit"),
    dpt!("23.003", "DPT_UpDown_Action", "Auf-/Ab-Aktion", "", "2-Bit Aufzählung (0=Auf, 1=Ab, 2=Auf/Ab, 3=Ab/Auf)", false, Some(0.0), Some(3.0), Some(1.0), "Sonnenschutz / Jalousie"),
    dpt!("23.102", "DPT_HVAC_PB_Action", "HVAC Taster-Aktion", "", "2-Bit Aufzählung (0..3)", false, Some(0.0), Some(3.0), Some(1.0), "Klima / Betriebsmodus"),

    // --- DPT 24..31 ---
    dpt!("24.001", "DPT_VarString_8859_1", "Variable Zeichenkette (ISO 8859-1)", "", "Variable ISO-8859-1-Zeichenkette (NUL-terminiert)", false, None, None, None, "Text / Zeichen"),
    dpt!("25.1000", "DPT_DoubleNibble", "Busy-/NAK-Wiederholungen", "", "8-Bit (High-Nibble Busy 0..3, Low-Nibble NAK 0..3)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("26.001", "DPT_SceneInfo", "Szeneninformation (Aktiv + Nr. 1..64)", "", "8-Bit (Bit 6: Inaktiv, Bits 0..5: Szene 0..63)", false, Some(0.0), Some(127.0), Some(1.0), "Szenen"),
    dpt!("27.001", "DPT_CombinedInfoOnOff", "Kombinierte Ein/Aus-Statusinfo (16 Ausgänge)", "", "4-Byte (16-Bit Maske + 16-Bit Ein/Aus)", false, None, None, None, "Beleuchtung / Schalten"),
    dpt!("28.001", "DPT_UTF-8", "Variable Zeichenkette (UTF-8)", "", "Variable UTF-8-Zeichenkette (NUL-terminiert)", false, None, None, None, "Text / Zeichen"),
    dpt!("29.010", "DPT_ActiveEnergy_V64", "Wirkenergie (Wh, 64-Bit)", "Wh", "64-Bit vorzeichenbehaftet (Wh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("29.011", "DPT_ApparantEnergy_V64", "Scheinenergie (VAh, 64-Bit)", "VAh", "64-Bit vorzeichenbehaftet (VAh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("29.012", "DPT_ReactiveEnergy_V64", "Blindenergie (VARh, 64-Bit)", "VARh", "64-Bit vorzeichenbehaftet (VARh)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("30.1010", "DPT_Channel_Activation_24", "Kanalaktivierung (24 Kanäle)", "", "24-Bit Bitfeld (Bit 0..23 = Kanal 1..24)", false, None, None, None, "System"),
    dpt!("31.101", "DPT_PB_Action_HVAC_Extended", "Erweiterte HVAC Taster-Aktion", "", "3-Bit Aufzählung (0..7)", false, Some(0.0), Some(7.0), Some(1.0), "Klima / Betriebsmodus"),

    // --- DPT 200..205, 218: LTE Verbund-DPTs mit Z8-Status ---
    dpt!("200.100", "DPT_Heat/Cool_Z", "Kühlen/Heizen mit Status (B1Z8)", "", "2-Byte (Bit 0 Heizen/Kühlen + Z8-Status)", false, None, None, None, "Klima / Heizung"),
    dpt!("200.101", "DPT_BinaryValue_Z", "Binärwert mit Status (B1Z8)", "", "2-Byte (Bit 0 Binärwert + Z8-Status)", false, None, None, None, "Allgemein"),
    dpt!("201.100", "DPT_HVACMode_Z", "HVAC Betriebsmodus mit Status (N8Z8)", "", "2-Byte (20.102 + Z8-Status)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("201.102", "DPT_DHWMode_Z", "Warmwasser-Modus mit Status (N8Z8)", "", "2-Byte (20.103 + Z8-Status)", false, None, None, None, "Klima / Heizung"),
    dpt!("201.104", "DPT_HVACContrMode_Z", "HVAC Regelmodus mit Status (N8Z8)", "", "2-Byte (20.105 + Z8-Status)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("201.105", "DPT_EnablH/Cstage_Z", "Freigabe Heiz-/Kühlstufe mit Status (N8Z8)", "", "2-Byte (20.116 + Z8-Status)", false, None, None, None, "Klima / Heizung"),
    dpt!("201.107", "DPT_BuildingMode_Z", "Gebäudemodus mit Status (N8Z8)", "", "2-Byte (20.002 + Z8-Status)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("201.108", "DPT_OccMode_Z", "Präsenzmodus mit Status (N8Z8)", "", "2-Byte (20.003 + Z8-Status)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("201.109", "DPT_HVACEmergMode_Z", "HVAC Notbetriebsmodus mit Status (N8Z8)", "", "2-Byte (20.106 + Z8-Status)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("202.001", "DPT_RelValue_Z", "Relativwert mit Status (U8Z8)", "%", "2-Byte (U8 % + Z8-Status)", false, Some(0.0), Some(255.0), Some(1.0), "Allgemein"),
    dpt!("202.002", "DPT_UCountValue8_Z", "Zählerwert 8-Bit mit Status (U8Z8)", "Impulse", "2-Byte (U8 + Z8-Status)", false, Some(0.0), Some(255.0), Some(1.0), "Zähler"),
    dpt!("203.002", "DPT_TimePeriodMsec_Z", "Zeitspanne ms mit Status (U16Z8)", "ms", "3-Byte (U16 ms + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("203.003", "DPT_TimePeriod10Msec_Z", "Zeitspanne 10 ms mit Status (U16Z8)", "ms", "3-Byte (U16 * 10 ms + Z8-Status)", false, Some(0.0), Some(655350.0), Some(10.0), "Zeitsteuerung"),
    dpt!("203.004", "DPT_TimePeriod100Msec_Z", "Zeitspanne 100 ms mit Status (U16Z8)", "ms", "3-Byte (U16 * 100 ms + Z8-Status)", false, Some(0.0), Some(6553500.0), Some(100.0), "Zeitsteuerung"),
    dpt!("203.005", "DPT_TimePeriodSec_Z", "Zeitspanne s mit Status (U16Z8)", "s", "3-Byte (U16 s + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("203.006", "DPT_TimePeriodMin_Z", "Zeitspanne min mit Status (U16Z8)", "min", "3-Byte (U16 min + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("203.007", "DPT_TimePeriodHrs_Z", "Zeitspanne h mit Status (U16Z8)", "h", "3-Byte (U16 h + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Zeitsteuerung"),
    dpt!("203.011", "DPT_UFlowRateLiter/h_Z", "Volumenstrom l/h mit Status (U16Z8)", "l/h", "3-Byte (U16 * 0.01 l/h + Z8-Status)", true, Some(0.0), Some(655.35), Some(0.01), "Klima / Heizung"),
    dpt!("203.012", "DPT_UCountValue16_Z", "Zählerwert 16-Bit mit Status (U16Z8)", "Impulse", "3-Byte (U16 + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Zähler"),
    dpt!("203.013", "DPT_UElCurrentµA_Z", "Elektrischer Strom µA mit Status (U16Z8)", "µA", "3-Byte (U16 * 0.01 µA + Z8-Status)", true, Some(0.0), Some(655.35), Some(0.01), "Energie / Messung"),
    dpt!("203.014", "DPT_PowerKW_Z", "Leistung kW mit Status (U16Z8)", "kW", "3-Byte (U16 kW + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Energie / Leistung"),
    dpt!("203.015", "DPT_AtmPressureAbs_Z", "Absoluter Luftdruck mit Status (U16Z8)", "mbar", "3-Byte (U16 * 0.05 mbar + Z8-Status)", true, Some(0.0), Some(3276.75), Some(0.05), "Wetter / Luftdruck"),
    dpt!("203.017", "DPT_PercentU16_Z", "Prozentwert hochauflösend mit Status (U16Z8)", "%", "3-Byte (U16 * 0.01 % + Z8-Status)", true, Some(0.0), Some(655.35), Some(0.01), "Allgemein"),
    dpt!("203.100", "DPT_HVACAirQual_Z", "Luftgüte ppm mit Status (U16Z8)", "ppm", "3-Byte (U16 ppm + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Luftgüte"),
    dpt!("203.101", "DPT_WindSpeed_Z", "Windgeschwindigkeit mit Status (U16Z8)", "m/s", "3-Byte (U16 * 0.01 m/s + Z8-Status)", true, Some(0.0), Some(655.35), Some(0.01), "Wetter / Wind"),
    dpt!("203.102", "DPT_SunIntensity_Z", "Sonnenintensität mit Status (U16Z8)", "W/m²", "3-Byte (U16 * 0.05 W/m² + Z8-Status)", true, Some(0.0), Some(3276.75), Some(0.05), "Wetter / Solar"),
    dpt!("203.104", "DPT_HVACAirFlowAbs_Z", "Luftvolumenstrom absolut mit Status (U16Z8)", "m³/h", "3-Byte (U16 m³/h + Z8-Status)", false, Some(0.0), Some(65535.0), Some(1.0), "Klima / Lüftung"),
    dpt!("204.001", "DPT_RelSignedValue_Z", "Relativwert vorzeichenbehaftet mit Status (V8Z8)", "", "2-Byte (V8 + Z8-Status)", false, Some(-128.0), Some(127.0), Some(1.0), "Allgemein"),
    dpt!("205.002", "DPT_DeltaTimeMsec_Z", "Zeitdifferenz ms mit Status (V16Z8)", "ms", "3-Byte (V16 ms + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("205.003", "DPT_DeltaTime10Msec_Z", "Zeitdifferenz 10 ms mit Status (V16Z8)", "ms", "3-Byte (V16 * 10 ms + Z8-Status)", false, Some(-327680.0), Some(327670.0), Some(10.0), "Zeitsteuerung"),
    dpt!("205.004", "DPT_DeltaTime100Msec_Z", "Zeitdifferenz 100 ms mit Status (V16Z8)", "ms", "3-Byte (V16 * 100 ms + Z8-Status)", false, Some(-3276800.0), Some(3276700.0), Some(100.0), "Zeitsteuerung"),
    dpt!("205.005", "DPT_DeltaTimeSec_Z", "Zeitdifferenz s mit Status (V16Z8)", "s", "3-Byte (V16 s + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("205.006", "DPT_DeltaTimeMin_Z", "Zeitdifferenz min mit Status (V16Z8)", "min", "3-Byte (V16 min + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("205.007", "DPT_DeltaTimeHrs_Z", "Zeitdifferenz h mit Status (V16Z8)", "h", "3-Byte (V16 h + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Zeitsteuerung"),
    dpt!("205.017", "DPT_Percent_V16_Z", "Prozentdifferenz hochauflösend mit Status (V16Z8)", "%", "3-Byte (V16 * 0.01 % + Z8-Status)", true, Some(-327.68), Some(327.67), Some(0.01), "Allgemein"),
    dpt!("205.100", "DPT_TempHVACAbs_Z", "HVAC Temperatur absolut mit Status (V16Z8)", "°C", "3-Byte (V16 * 0.02 °C + Z8-Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("205.101", "DPT_TempHVACRel_Z", "HVAC Temperatur relativ mit Status (V16Z8)", "K", "3-Byte (V16 * 0.02 K + Z8-Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("205.102", "DPT_HVACAirFlowRel_Z", "Luftvolumenstrom relativ mit Status (V16Z8)", "m³/h", "3-Byte (V16 m³/h + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Klima / Lüftung"),
    dpt!("205.103", "DPT_HVACAirQualRel_Z", "Luftgüte relativ mit Status (V16Z8)", "ppm", "3-Byte (V16 ppm + Z8-Status)", false, Some(-32768.0), Some(32767.0), Some(1.0), "Klima / Luftgüte"),
    dpt!("218.001", "DPT_VolumeLiter_Z", "Volumen Liter mit Status (V32Z8)", "l", "5-Byte (V32 l + Z8-Status)", false, None, None, Some(1.0), "Energie / Zähler"),
    dpt!("218.002", "DPT_FlowRate_m3/h_Z", "Durchfluss m³/h mit Status (V32Z8)", "m³/h", "5-Byte (V32 m³/h + Z8-Status)", false, None, None, Some(1.0), "Energie / Zähler"),

    // --- DPT 206..284: Erweiterte Verbund-DPTs ---
    dpt!("206.100", "DPT_HVACModeNext", "Nächster HVAC Betriebsmodus mit Verzögerung", "", "3-Byte (U16 Minuten + 20.102)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("206.102", "DPT_DHWModeNext", "Nächster Warmwasser-Modus mit Verzögerung", "", "3-Byte (U16 Minuten + 20.103)", false, None, None, None, "Klima / Heizung"),
    dpt!("206.104", "DPT_OccModeNext", "Nächster Präsenzmodus mit Verzögerung", "", "3-Byte (U16 Minuten + 20.003)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("206.105", "DPT_BuildingModeNext", "Nächster Gebäudemodus mit Verzögerung", "", "3-Byte (U16 Minuten + 20.002)", false, None, None, None, "Klima / Betriebsmodus"),
    dpt!("207.100", "DPT_StatusBUC", "Brenner-/Kesselstatus (U8B8)", "%", "2-Byte (U8 Leistung % + B8 Status)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Heizung"),
    dpt!("207.101", "DPT_LockSign", "Sperrsignal Leistungsreduktion (U8B8)", "%", "2-Byte (U8 Reduktion % + B8 Status)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Lastmanagement"),
    dpt!("207.102", "DPT_ValueDemBOC", "Kesselregler-Anforderung (U8B8)", "%", "2-Byte (U8 Anforderung % + B8 Stufen)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Heizung"),
    dpt!("207.104", "DPT_ActPosDemAbs", "Ventilposition Sollwert absolut (U8B8)", "%", "2-Byte (U8 Position % + B8 Status)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Heizung"),
    dpt!("207.105", "DPT_StatusAct", "Stellantriebs-Status (U8B8)", "%", "2-Byte (U8 Position % + B8 Status)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Heizung"),
    dpt!("207.600", "DPT_StatusLightingActuator", "Status Beleuchtungsaktor (U8B8)", "%", "2-Byte (U8 Helligkeit % + B8 Attribute)", false, Some(0.0), Some(100.0), Some(1.0), "Beleuchtung"),
    dpt!("209.100", "DPT_StatusHPM", "Wärmeerzeuger-Manager Status (V16B8)", "°C", "3-Byte (V16 * 0.02 °C + B8 Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("209.101", "DPT_TempRoomDemAbs", "Raumtemperatur-Anforderung absolut (V16B8)", "°C", "3-Byte (V16 * 0.02 °C + B8 Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("209.102", "DPT_StatusCPM", "Kälteerzeuger-Manager Status (V16B8)", "°C", "3-Byte (V16 * 0.02 °C + B8 Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Kühlung"),
    dpt!("209.103", "DPT_StatusWTC", "Wassertemperaturregler-Status (V16B8)", "°C", "3-Byte (V16 * 0.02 °C + B8 Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("210.100", "DPT_TempFlowWaterDemAbs", "Vorlauftemperatur-Anforderung absolut (V16B16)", "°C", "4-Byte (V16 * 0.02 °C + B16 Status)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("211.100", "DPT_EnergyDemWater", "Energiebedarf Wasser (U8N8)", "%", "2-Byte (U8 Bedarf % + N8 Regelmodus)", false, Some(0.0), Some(100.0), Some(1.0), "Klima / Heizung"),
    dpt!("212.100", "DPT_TempRoomSetpSetShift[3]", "3x Raumsollwert-Verschiebung (V16x3)", "K", "6-Byte (3x V16 * 0.02 K: Komfort/Standby/Eco)", true, Some(-655.34), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("212.101", "DPT_TempRoomSetpSet[3]", "3x Raumsollwert absolut (V16x3)", "°C", "6-Byte (3x V16 * 0.02 °C: Komfort/Standby/Eco)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("213.100", "DPT_TempRoomSetpSet[4]", "4x Raumsollwert absolut (V16x4)", "°C", "8-Byte (4x V16 * 0.02 °C)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("213.101", "DPT_TempDHWSetpSet[4]", "4x Warmwasser-Sollwert (V16x4)", "°C", "8-Byte (4x V16 * 0.02 °C)", true, Some(-273.0), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("213.102", "DPT_TempRoomSetpSetShift[4]", "4x Raumsollwert-Verschiebung (V16x4)", "K", "8-Byte (4x V16 * 0.02 K)", true, Some(-655.34), Some(655.34), Some(0.02), "Klima / Heizung"),
    dpt!("214.100", "DPT_PowerFlowWaterDemHPM", "Wärmeerzeuger Vorlauf- & Leistungsanforderung", "", "4-Byte (V16 °C + U8 % + B8 Status)", true, None, None, None, "Klima / Heizung"),
    dpt!("214.101", "DPT_PowerFlowWaterDemCPM", "Kälteerzeuger Vorlauf- & Leistungsanforderung", "", "4-Byte (V16 °C + U8 % + B8 Status)", true, None, None, None, "Klima / Kühlung"),
    dpt!("215.100", "DPT_StatusBOC", "Kesselregler-Status (V16U8B16)", "", "5-Byte (V16 °C + U8 % + B16 Status)", true, None, None, None, "Klima / Heizung"),
    dpt!("215.101", "DPT_StatusCC", "Kältemaschinen-Status (V16U8B16)", "", "5-Byte (V16 °C + U8 % + B16 Status)", true, None, None, None, "Klima / Kühlung"),
    dpt!("216.100", "DPT_SpecHeatProd", "Wärmeerzeuger-Spezifikation (U16U8N8B8)", "", "5-Byte (Nennleistung kW, Limit %, Typ, Brennstoff)", false, None, None, None, "Klima / Heizung"),
    dpt!("217.001", "DPT_Version", "DPT-Versionsnummer (U5U5U6)", "", "2-Byte Version (Magic.Version.Revision)", false, None, None, None, "System"),
    dpt!("219.001", "DPT_AlarmInfo", "Alarminformation (6 Byte)", "", "6-Byte (LogNr, Prio, Bereich, Fehlerklasse, Status, Alarm)", false, None, None, None, "Sicherheit / Alarm"),
    dpt!("220.100", "DPT_TempHVACAbsNext", "Nächste HVAC Temperatur mit Verzögerung", "°C", "4-Byte (U16 min + V16 * 0.02 °C)", true, None, None, None, "Klima / Heizung"),
    dpt!("221.001", "DPT_SerNum", "KNX Geräteseriennummer (6 Byte)", "", "6-Byte (16-Bit Hersteller + 32-Bit Seriennummer)", false, None, None, None, "System"),
    dpt!("222.100", "DPT_TempRoomSetpSetF16[3]", "3x Raumsollwert F16 (Komfort/Standby/Eco)", "°C", "6-Byte (3x F16 °C)", true, Some(-273.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("222.101", "DPT_TempRoomSetpSetShiftF16[3]", "3x Raumsollwert-Verschiebung F16", "°C", "6-Byte (3x F16 K)", true, Some(-670760.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("223.100", "DPT_EnergyDemAir", "Energiebedarf Luft (V8N8N8)", "%", "3-Byte (V8 % + Regelmodus + Notbetriebsmodus)", false, Some(-100.0), Some(100.0), Some(1.0), "Klima / Lüftung"),
    dpt!("224.100", "DPT_TempSupplyAirSetpSet", "Zulufttemperatur-Sollwerte (V16V16N8N8)", "°C", "6-Byte (Kühlen/Heizen * 0.02 °C + Modi)", true, None, None, None, "Klima / Lüftung"),
    dpt!("225.001", "DPT_ScalingSpeed", "Dimmgeschwindigkeit (100 ms + %)", "", "3-Byte (U16 * 100 ms + U8 0..100 %)", false, None, None, None, "Beleuchtung / Dimmen"),
    dpt!("225.002", "DPT_Scaling_Step_Time", "Dimmschrittzeit (1 ms + %)", "", "3-Byte (U16 ms + U8 0..100 %)", false, None, None, None, "Beleuchtung / Dimmen"),
    dpt!("225.003", "DPT_TariffNext", "Nächster Tarif mit Verzögerung", "", "3-Byte (U16 min + U8 Tarif)", false, None, None, None, "Energie / Tarif"),
    dpt!("228.1000", "DPT_Adaptive_Selection", "Adaptive Auswahl (U5N3)", "", "8-Bit (Prio U5 + Größe N3)", false, Some(0.0), Some(255.0), Some(1.0), "System"),
    dpt!("229.001", "DPT_MeteringValue", "Zählerwert mit VIF & Status (V32N8Z8)", "", "6-Byte (V32 Wert + N8 VIF + Z8 Status)", false, None, None, None, "Energie / Zähler"),
    dpt!("230.1000", "DPT_MBus_Address", "M-Bus Geräteadresse (8 Byte)", "", "8-Byte (Hersteller, ID, Version, Medium)", false, None, None, None, "Energie / Zähler"),
    dpt!("231.001", "DPT_Locale_ASCII", "Gebietsschema (4-Byte ASCII, z.B. de-DE)", "", "4-Byte ASCII (Sprache + Region)", false, None, None, None, "System"),
    dpt!("232.600", "DPT_Colour_RGB", "RGB Farbwert (Rot, Grün, Blau)", "RGB", "3-Byte (R 0..255, G 0..255, B 0..255)", false, Some(0.0), Some(16777215.0), Some(1.0), "Beleuchtung / Farbe"),
    dpt!("234.001", "DPT_LanguageCodeAlpha2_ASCII", "Sprachcode ISO 639-1 (2-Byte ASCII)", "", "2-Byte ASCII (z.B. de, en)", false, None, None, None, "System"),
    dpt!("234.002", "DPT_RegionCodeAlpha2_ASCII", "Ländercode ISO 3166-1 (2-Byte ASCII)", "", "2-Byte ASCII (z.B. DE, AT)", false, None, None, None, "System"),
    dpt!("235.001", "DPT_Tariff_ActiveEnergy", "Wirkenergie mit Tarif & Gültigkeit (6 Byte)", "Wh", "6-Byte (V32 Wh + U8 Tarif + B8 invertierte Gültigkeit)", false, None, None, None, "Energie / Zähler"),
    dpt!("236.001", "DPT_Prioritised_Mode_Control", "Priorisierte Betriebsartensteuerung (B1N3N4)", "", "1-Byte (Aktiv/Deaktiv + Prio + Modus)", false, Some(0.0), Some(255.0), Some(1.0), "Klima / Betriebsmodus"),
    dpt!("237.600", "DPT_DALI_Control_Gear_Diagnostic", "DALI Betriebsgerät-Diagnose (2 Byte)", "", "2-Byte (Fehlerflags + Adresse)", false, Some(0.0), Some(65535.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("238.001", "DPT_SceneConfig", "Szenenkonfiguration (B2U6)", "", "1-Byte (Speichern/Aktiv + Szene 1..64)", false, Some(0.0), Some(255.0), Some(1.0), "Szenen"),
    dpt!("238.600", "DPT_DALI_Diagnostics", "DALI Diagnose (B2U6)", "", "1-Byte (Ballast/Lampe Fehler + DALI-Adresse)", false, Some(0.0), Some(255.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("239.001", "DPT_FlaggedScaling", "Skalierter Wert mit Aktiv-Flag (U8r7B1)", "%", "2-Byte (U8 0..100 % + Bit 0 Aktiv)", false, Some(0.0), Some(100.0), Some(1.0), "Allgemein"),
    dpt!("240.800", "DPT_CombinedPosition", "Kombinierte Jalousieposition (Behang + Lamelle)", "%", "3-Byte (Behang %, Lamelle %, Gültigkeitsbits)", false, None, None, None, "Sonnenschutz / Jalousie"),
    dpt!("241.800", "DPT_StatusSAB", "Status Jalousie-/Rollladenaktor (4 Byte)", "%", "4-Byte (Behang %, Lamelle %, B16 Status)", false, None, None, None, "Sonnenschutz / Jalousie"),
    dpt!("242.600", "DPT_Colour_xyY", "xyY Farbwert (CIE-Farbraum + Helligkeit)", "", "6-Byte (x, y: 0..1, Helligkeit: 0..100 %, Gültigkeit)", true, None, None, None, "Beleuchtung / Farbe"),
    dpt!("243.600", "DPT_Colour_Transition_xyY", "xyY Farbübergang mit Zeit (8 Byte)", "", "8-Byte (Zeit * 100 ms + xyY + Gültigkeit)", true, None, None, None, "Beleuchtung / Farbe"),
    dpt!("244.600", "DPT_Converter_Status", "DALI Notlicht-Konverterstatus (2 Byte)", "", "2-Byte (Modus, HW-Status, Testflags)", false, None, None, None, "Beleuchtung / DALI"),
    dpt!("245.600", "DPT_Converter_Test_Result", "DALI Notlicht-Testergebnis (6 Byte)", "", "6-Byte (FT/DT/PDT Ergebnisse + Testzeit)", false, None, None, None, "Beleuchtung / DALI"),
    dpt!("246.600", "DPT_Battery_Info", "Batterieinformation (DALI Notlicht)", "%", "2-Byte (Statusflags + Ladestand 0..100 % / 255=Unbekannt)", false, Some(0.0), Some(100.0), Some(1.0), "Beleuchtung / DALI"),
    dpt!("247.600", "DPT_Converter_Test_Info", "DALI Notlicht-Testinfo (12 Byte)", "", "12-Byte (Startzeit 19.001 + Intervall h + Dauer s)", false, None, None, None, "Beleuchtung / DALI"),
    dpt!("248.600", "DPT_Converter_Info_Fix", "DALI Notlicht-Geräteinfo fest (5 Byte)", "", "5-Byte (InfoGültig, Min/Max-Level, Nennzeit, Features)", false, None, None, None, "Beleuchtung / DALI"),
    dpt!("249.600", "DPT_Brightness_Colour_Temperature_Transition", "Übergang Helligkeit & Farbtemperatur (6 Byte)", "", "6-Byte (Zeit 100 ms, Kelvin, Helligkeit %, Maske)", false, None, None, None, "Beleuchtung / Tunable White"),
    dpt!("250.600", "DPT_Brightness_Colour_Temperature_Control", "Relative Steuerung Helligkeit & Farbtemperatur", "", "3-Byte (CCT-Schritt, CB-Schritt, Gültigkeitsmaske)", false, None, None, None, "Beleuchtung / Tunable White"),
    dpt!("251.600", "DPT_Colour_RGBW", "RGBW Farbwert (Rot, Grün, Blau, Weiß)", "%", "6-Byte (R/G/B/W 0..100 %, Byte 5 Gültigkeitsmaske)", false, None, None, None, "Beleuchtung / Farbe"),
    dpt!("252.600", "DPT_Relative_Control_RGBW", "Relative Steuerung RGBW (5 Byte)", "", "5-Byte (R/G/B/W Relativschritte + Gültigkeitsmaske)", false, None, None, None, "Beleuchtung / Farbe"),
    dpt!("253.600", "DPT_Relative_Control_xyY", "Relative Steuerung xyY (4 Byte)", "", "4-Byte (Sättigung/Farbe/Helligkeit + Maske)", false, None, None, None, "Beleuchtung / Farbe"),
    dpt!("254.600", "DPT_Relative_Control_RGB", "Relative Steuerung RGB (3 Byte)", "", "3-Byte (R/G/B Relativschritte)", false, None, None, None, "Beleuchtung / Farbe"),
    dpt!("255.001", "DPT_GeographicalLocation", "Geografische Position (Länge / Breite)", "°", "8-Byte (2x IEEE Float: Längen-/Breitengrad)", true, None, None, None, "Wetter / Standort"),
    dpt!("256.001", "DPT_DateTime_Period", "Zeitraum (Start- & Endzeitpunkt, 16 Byte)", "", "16-Byte (2x 19.001 Datum/Uhrzeit)", false, None, None, None, "Zeitsteuerung"),
    dpt!("257.1200", "DPT_Value_Electric_Current_3", "3-Phasen Strom (L1/L2/L3 in A)", "A", "12-Byte (3x IEEE Float A)", true, None, None, None, "Energie / Messung"),
    dpt!("257.1201", "DPT_Value_Electric_Potential_3", "3-Phasen Spannung (L1/L2/L3 in V)", "V", "12-Byte (3x IEEE Float V)", true, None, None, None, "Energie / Messung"),
    dpt!("257.1202", "DPT_Value_ApparentPower_3", "3-Phasen Scheinleistung (L1/L2/L3 in VA)", "VA", "12-Byte (3x IEEE Float VA)", true, None, None, None, "Energie / Messung"),
    dpt!("265.001", "DPT_DateTime_Switch", "Zeitstempel + Schalten (9 Byte)", "", "9-Byte (19.001 + 1.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.005", "DPT_DateTime_Alarm", "Zeitstempel + Alarm (9 Byte)", "", "9-Byte (19.001 + 1.005)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.009", "DPT_DateTime_OpenClose", "Zeitstempel + Öffnen/Schließen (9 Byte)", "", "9-Byte (19.001 + 1.009)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.011", "DPT_DateTime_State", "Zeitstempel + Zustand (9 Byte)", "", "9-Byte (19.001 + 1.011)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.012", "DPT_DateTime_Invert", "Zeitstempel + Invertierung (9 Byte)", "", "9-Byte (19.001 + 1.012)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.1200", "DPT_DateTime_ConsumerProducer", "Zeitstempel + Verbraucher/Erzeuger (9 Byte)", "", "9-Byte (19.001 + 1.1200)", false, None, None, None, "Energie / Zähler"),
    dpt!("265.1201", "DPT_DateTime_EnergyDirection", "Zeitstempel + Energierichtung (9 Byte)", "", "9-Byte (19.001 + 1.1201)", false, None, None, None, "Energie / Zähler"),
    dpt!("266.027", "DPT_DateTime_Value_Electric_Potential", "Zeitstempel + Spannung (12 Byte)", "V", "12-Byte (19.001 + IEEE Float V)", true, None, None, None, "Energie / Messung"),
    dpt!("266.056", "DPT_DateTime_Value_Power", "Zeitstempel + Leistung (12 Byte)", "W", "12-Byte (19.001 + IEEE Float W)", true, None, None, None, "Energie / Messung"),
    dpt!("266.080", "DPT_DateTime_Value_ApparentPower", "Zeitstempel + Scheinleistung (12 Byte)", "VA", "12-Byte (19.001 + IEEE Float VA)", true, None, None, None, "Energie / Messung"),
    dpt!("267.001", "DPT_DateTime_UTF-8", "Zeitstempel + UTF-8 Text", "", "8-Byte 19.001 + UTF-8 Zeichenkette", false, None, None, None, "Text / Zeichen"),
    dpt!("268.1203", "DPT_DateTime_Breaker_Status", "Zeitstempel + Leistungsschalter-Status", "", "9-Byte (19.001 + 20.1203)", false, None, None, None, "Energie / Zähler"),
    dpt!("268.1204", "DPT_DateTime_Euridis_Communication_Interface_Status", "Zeitstempel + Euridis-Status", "", "9-Byte (19.001 + 20.1204)", false, None, None, None, "Energie / Zähler"),
    dpt!("268.1205", "DPT_DateTime_PLC_Status", "Zeitstempel + PLC-Status", "", "9-Byte (19.001 + 20.1205)", false, None, None, None, "Energie / Zähler"),
    dpt!("268.1206", "DPT_DateTime_Peak_Notice", "Zeitstempel + Lastspitzen-Vorankündigung", "", "9-Byte (19.001 + 20.1206)", false, None, None, None, "Energie / Zähler"),
    dpt!("269.1200", "DPT_DateTime_Tariff_ActiveEnergy", "Zeitstempel + Wirkenergie mit Tarif (14 Byte)", "Wh", "14-Byte (19.001 + 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("270.1200", "DPT_DateTime_Value_Electric_Current_3", "Zeitstempel + 3-Phasen Strom (20 Byte)", "A", "20-Byte (19.001 + 257.1200)", true, None, None, None, "Energie / Messung"),
    dpt!("270.1201", "DPT_DateTime_Value_Electric_Potential_3", "Zeitstempel + 3-Phasen Spannung (20 Byte)", "V", "20-Byte (19.001 + 257.1201)", true, None, None, None, "Energie / Messung"),
    dpt!("270.1202", "DPT_DateTime_Value_ApparentPower_3", "Zeitstempel + 3-Phasen Scheinleistung (20 Byte)", "VA", "20-Byte (19.001 + 257.1202)", true, None, None, None, "Energie / Messung"),
    dpt!("271.1200", "DPT_TariffDayProfile", "Tarif-Tagesprofil (7 Byte)", "", "7-Byte (Uhrzeit, Eintrag, Tarif, Profil, Kontakte)", false, None, None, None, "Energie / Tarif"),
    dpt!("272.600", "DPT_Converter_Info", "DALI Notlicht-Konverterinfo (7 Byte)", "", "7-Byte (InfoGültig, Not-/Gesamtzeit, Level, SA)", false, None, None, None, "Beleuchtung / DALI"),
    dpt!("273.001", "DPT_Forecast_Temperature", "Wettervorhersage Temperatur (8 Byte)", "°C", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 °C)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.002", "DPT_Forecast_WindSpeed", "Wettervorhersage Windgeschwindigkeit (8 Byte)", "m/s", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 m/s)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.003", "DPT_Forecast_RelativeHumidity", "Wettervorhersage rel. Luftfeuchte (8 Byte)", "%", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 %)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.004", "DPT_Forecast_AbsoluteHumidity", "Wettervorhersage abs. Luftfeuchte (8 Byte)", "%", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 %)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.005", "DPT_Forecast_CO2", "Wettervorhersage CO2 (8 Byte)", "ppm", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 ppm)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.006", "DPT_Forecast_AirPollutants", "Wettervorhersage Luftschadstoffe (8 Byte)", "µg/m³", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 µg/m³)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("273.007", "DPT_Forecast_SunIntensity", "Wettervorhersage Sonnenintensität (8 Byte)", "W/m²", "8-Byte (Maske, Delay min, Wahrsch. %, Max/Min F16 W/m²)", true, None, None, None, "Wetter / Vorhersage"),
    dpt!("274.001", "DPT_Forecast_Wind_Direction", "Wettervorhersage Windrichtung (6 Byte)", "°", "6-Byte (Maske, Delay min, Wahrsch. %, Max/Min U8 °)", false, None, None, None, "Wetter / Vorhersage"),
    dpt!("275.100", "DPT_TempRoomSetpSetF16[4]", "4x Raumsollwert F16 (Komfort/Standby/Eco/Schutz)", "°C", "8-Byte (4x F16 °C)", true, Some(-273.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("275.101", "DPT_TempRoomSetpSetShiftF16[4]", "4x Raumsollwert-Verschiebung F16", "°C", "8-Byte (4x F16 K)", true, Some(-273.0), Some(670760.0), Some(0.1), "Klima / Heizung"),
    dpt!("276.1200", "DPT_ERL_Status", "ERL-Status (4 Byte)", "", "4-Byte (3x Duty Cycle % + 5 Statusflags)", false, None, None, None, "Energie / Zähler"),
    dpt!("277.1200", "DPT_4_EnergyRegisters", "4 Energieregister (36 Byte)", "Wh", "36-Byte (12-Byte Name + 4x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("278.1200", "DPT_5_EnergyRegisters", "5 Energieregister (42 Byte)", "Wh", "42-Byte (12-Byte Name + 5x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("279.1200", "DPT_6_EnergyRegisters", "6 Energieregister (48 Byte)", "Wh", "48-Byte (12-Byte Name + 6x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("280.1200", "DPT_11_EnergyRegisters", "11 Energieregister (78 Byte)", "Wh", "78-Byte (12-Byte Name + 11x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("281.1200", "DPT_DateTime_4_EnergyRegisters", "Zeitstempel + 4 Energieregister (44 Byte)", "Wh", "44-Byte (19.001 + 12-Byte Name + 4x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("282.1200", "DPT_DateTime_5_EnergyRegisters", "Zeitstempel + 5 Energieregister (50 Byte)", "Wh", "50-Byte (19.001 + 12-Byte Name + 5x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("283.1200", "DPT_DateTime_6_EnergyRegisters", "Zeitstempel + 6 Energieregister (56 Byte)", "Wh", "56-Byte (19.001 + 12-Byte Name + 6x 235.001)", false, None, None, None, "Energie / Zähler"),
    dpt!("284.1200", "DPT_DateTime_11_EnergyRegisters", "Zeitstempel + 11 Energieregister (86 Byte)", "Wh", "86-Byte (19.001 + 12-Byte Name + 11x 235.001)", false, None, None, None, "Energie / Zähler"),
];

/// Normalizes any input DPT string (e.g. "DPST-7-5", "DPST-1-5 DPST-1-6", "DPT-7", "7.5", "7.005", "7") to standard format "7.005"
pub fn normalize_dpt(raw: &str) -> String {
    // ETS IDREFS can contain whitespace-separated tokens (e.g. "DPST-1-5 DPST-1-6"); take the first valid token.
    let first_token = raw.split_whitespace().next().unwrap_or("").trim();
    if first_token.is_empty() {
        return "1.001".to_string();
    }

    let upper = first_token.to_ascii_uppercase();
    let clean = if let Some(rest) = upper.strip_prefix("DPST-").or_else(|| upper.strip_prefix("DPST_")) {
        let mut parts = rest.split(['-', '_']);
        if let (Some(main_str), Some(sub_str)) = (parts.next(), parts.next()) {
            if let (Ok(main), Ok(sub)) = (main_str.parse::<u32>(), sub_str.parse::<u32>()) {
                return format!("{}.{:03}", main, sub);
            }
        }
        first_token
    } else if let Some(rest) = upper.strip_prefix("DPT-").or_else(|| upper.strip_prefix("DPT_")) {
        if !rest.contains('.') {
            if let Ok(main) = rest.parse::<u32>() {
                return format!("{}.001", main);
            }
            return "1.001".to_string();
        }
        // Return slice of original token skipping the 4-char prefix ("DPT-" / "DPT_")
        &first_token[4..]
    } else {
        first_token
    };

    if let Some((main_str, sub_str)) = clean.split_once('.') {
        if let (Ok(main), Ok(sub)) = (main_str.parse::<u32>(), sub_str.parse::<u32>()) {
            return format!("{}.{:03}", main, sub);
        }
        clean.to_string()
    } else if let Ok(num) = clean.parse::<u32>() {
        format!("{}.001", num)
    } else {
        clean.to_string()
    }
}

/// Finds metadata for a given DPT string
pub fn lookup_dpt(dpt: &str) -> Option<&'static DptMeta> {
    let normalized = normalize_dpt(dpt);
    if let Some(meta) = STANDARD_DPTS.iter().find(|d| d.id == normalized) {
        return Some(meta);
    }

    // Fallback: match by main DPT prefix (e.g. "7." -> first DPT 7 meta)
    let main_prefix = normalized.split('.').next().unwrap_or("");
    let prefix_dot = format!("{}.", main_prefix);
    STANDARD_DPTS.iter().find(|d| d.id.starts_with(&prefix_dot))
}

/// Returns the unit for an exact DPT ID without falling back to another subtype's unit.
fn exact_dpt_unit(normalized_dpt: &str) -> &'static str {
    STANDARD_DPTS
        .iter()
        .find(|d| d.id == normalized_dpt)
        .map(|m| m.unit)
        .unwrap_or("")
}

/// Parses a JSON value as a KNX DPT 1.xxx boolean (`true`/`1`/`"1"`/`"true"`/`"on"`/`"ein"`, etc.).
pub fn parse_dpt1_bool(value: &serde_json::Value) -> Option<bool> {
    match value {
        serde_json::Value::Bool(b) => Some(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i != 0)
            } else if let Some(u) = n.as_u64() {
                Some(u != 0)
            } else {
                n.as_f64().map(|f| f != 0.0)
            }
        }
        serde_json::Value::String(s) => match s.trim().to_lowercase().as_str() {
            "1" | "true" | "on" | "ein" | "ja" | "yes" => Some(true),
            "0" | "false" | "off" | "aus" | "nein" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn format_hex(payload: &[u8]) -> String {
    payload
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_dpt1_label(sub: &str, val: u8) -> &'static str {
    let on = (val & 0x01) != 0;
    match sub {
        "002" => if on { "Wahr (1)" } else { "Falsch (0)" },
        "003" => if on { "Freigeben (1)" } else { "Sperren (0)" },
        "004" => if on { "Rampe (1)" } else { "Keine Rampe (0)" },
        "005" => if on { "Alarm (1)" } else { "Kein Alarm (0)" },
        "006" => if on { "Hoch (1)" } else { "Niedrig (0)" },
        "007" => if on { "Erhöhen (1)" } else { "Verringern (0)" },
        "008" => if on { "Ab (1)" } else { "Auf (0)" },
        "009" => if on { "Schließen (1)" } else { "Öffnen (0)" },
        "010" => if on { "Start (1)" } else { "Stop (0)" },
        "011" => if on { "Aktiv (1)" } else { "Inaktiv (0)" },
        "012" => if on { "Invertiert (1)" } else { "Nicht invertiert (0)" },
        "013" => if on { "Zyklisch (1)" } else { "Start/Stop (0)" },
        "014" => if on { "Berechnet (1)" } else { "Fest (0)" },
        "015" => if on { "Reset (1)" } else { "Keine Aktion (0)" },
        "016" => if on { "Quittieren (1)" } else { "Keine Aktion (0)" },
        "017" => if on { "Trigger (1)" } else { "Trigger (0)" },
        "018" => if on { "Belegt (1)" } else { "Nicht belegt (0)" },
        "019" => if on { "Offen (1)" } else { "Geschlossen (0)" },
        "021" => if on { "UND (1)" } else { "ODER (0)" },
        "022" => if on { "Szene B (1)" } else { "Szene A (0)" },
        "023" => if on { "Jalousie Auf/Ab+Stop (1)" } else { "Rollladen Auf/Ab (0)" },
        "024" => if on { "Nacht (1)" } else { "Tag (0)" },
        "100" => if on { "Heizen (1)" } else { "Kühlen (0)" },
        "1200" => if on { "Erzeuger (1)" } else { "Verbraucher (0)" },
        "1201" => if on { "Negativ (1)" } else { "Positiv (0)" },
        _ => if on { "EIN (1)" } else { "AUS (0)" },
    }
}

fn sanitize_ascii_bytes(bytes: &[u8]) -> String {
    let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = String::with_capacity(nul_pos);
    for &b in &bytes[..nul_pos] {
        if (0x20..=0x7E).contains(&b) {
            out.push(char::from(b));
        } else if b > 0x7F {
            out.push('?');
        }
        // C0 (<0x20) and DEL (0x7F) stripped for XML-1.0 safety
    }
    out
}

fn sanitize_iso_8859_1_bytes(bytes: &[u8]) -> String {
    let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = String::with_capacity(nul_pos);
    for &b in &bytes[..nul_pos] {
        if (0x20..=0x7E).contains(&b) || b >= 0xA0 {
            out.push(char::from(b));
        }
        // C0 (<0x20) and C1 (0x7F..=0x9F) stripped for XML-1.0 safety
    }
    out
}

fn sanitize_utf8_bytes(bytes: &[u8]) -> String {
    let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..nul_pos])
        .chars()
        .filter(|&c| !c.is_control())
        .collect()
}

fn weekday_de(dow: u8) -> Option<&'static str> {
    match dow {
        1 => Some("Mo"),
        2 => Some("Di"),
        3 => Some("Mi"),
        4 => Some("Do"),
        5 => Some("Fr"),
        6 => Some("Sa"),
        7 => Some("So"),
        _ => None,
    }
}

fn decode_dpt10(payload: &[u8]) -> String {
    let dow = (payload[0] >> 5) & 0x07;
    let hour = payload[0] & 0x1F;
    let min = payload[1] & 0x3F;
    let sec = payload[2] & 0x3F;
    if hour > 23 || min > 59 || sec > 59 {
        return "Ungültig".to_string();
    }
    if let Some(wd) = weekday_de(dow) {
        format!("{} {:02}:{:02}:{:02}", wd, hour, min, sec)
    } else {
        format!("{:02}:{:02}:{:02}", hour, min, sec)
    }
}

fn decode_dpt11(payload: &[u8]) -> String {
    let day = payload[0] & 0x1F;
    let month = payload[1] & 0x0F;
    let yr_raw = payload[2] & 0x7F;
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) || yr_raw > 99 {
        return "Ungültig".to_string();
    }
    let year: u16 = if yr_raw >= 90 { 1900 + yr_raw as u16 } else { 2000 + yr_raw as u16 };
    format!("{:02}.{:02}.{:04}", day, month, year)
}

fn decode_dpt19(payload: &[u8]) -> String {
    let year = 1900u16 + payload[0] as u16;
    let month = payload[1] & 0x0F;
    let day = payload[2] & 0x1F;
    let dow = (payload[3] >> 5) & 0x07;
    let hour = payload[3] & 0x1F;
    let minute = payload[4] & 0x3F;
    let second = payload[5] & 0x3F;
    let flags = payload[6];

    let fault = (flags & 0x80) != 0;
    let no_year = (flags & 0x10) != 0;
    let no_date = (flags & 0x08) != 0;
    let no_dow = (flags & 0x04) != 0;
    let no_time = (flags & 0x02) != 0;

    if no_date && no_time {
        return if fault { "Ungültig (Fehler)".to_string() } else { "Ungültig".to_string() };
    }

    let mut parts: Vec<String> = Vec::with_capacity(3);
    if !no_dow {
        if let Some(wd) = weekday_de(dow) {
            parts.push(wd.to_string());
        }
    }
    if !no_date {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return "Ungültig".to_string();
        }
        if !no_year {
            parts.push(format!("{:02}.{:02}.{:04}", day, month, year));
        } else {
            parts.push(format!("{:02}.{:02}.", day, month));
        }
    }
    if !no_time {
        if hour > 24 || minute > 59 || second > 59 || (hour == 24 && (minute != 0 || second != 0)) {
            return "Ungültig".to_string();
        }
        parts.push(format!("{:02}:{:02}:{:02}", hour, minute, second));
    }

    let joined = parts.join(" ");
    if fault {
        if joined.is_empty() {
            "Ungültig (Fehler)".to_string()
        } else {
            format!("{} [Fehler]", joined)
        }
    } else if joined.is_empty() {
        "Ungültig".to_string()
    } else {
        joined
    }
}

fn decode_dpt20_enum(sub: &str, val: u8) -> String {
    match sub {
        "001" | "112" => match val {
            0 => "Autonom".to_string(),
            1 => if sub == "001" { "Slave".to_string() } else { "Master".to_string() },
            2 => if sub == "001" { "Master".to_string() } else { "Slave".to_string() },
            _ => format!("Wert {}", val),
        },
        "002" => match val {
            0 => "Gebäude genutzt".to_string(),
            1 => "Gebäude ungenutzt".to_string(),
            2 => "Gebäudeschutz".to_string(),
            _ => format!("Wert {}", val),
        },
        "003" => match val {
            0 => "Belegt".to_string(),
            1 => "Standby".to_string(),
            2 => "Unbelegt".to_string(),
            _ => format!("Wert {}", val),
        },
        "004" => match val {
            0 => "Hoch".to_string(),
            1 => "Mittel".to_string(),
            2 => "Niedrig".to_string(),
            3 => "Leer (Void)".to_string(),
            _ => format!("Wert {}", val),
        },
        "005" => match val {
            0 => "Normal".to_string(),
            1 => "Anwesenheitssimulation".to_string(),
            2 => "Nachtrundgang".to_string(),
            _ => format!("Wert {}", val),
        },
        "006" => match val {
            0 => "Kein Fehler".to_string(),
            1 => "System / Allgemein".to_string(),
            10 => "HLK Allgemein".to_string(),
            11 => "HLK Warmwasser".to_string(),
            12 => "HLK Elektroheizung".to_string(),
            13 => "HLK Raumgerät".to_string(),
            14 => "HLK Lüftung/Klima".to_string(),
            20 => "Beleuchtung".to_string(),
            30 => "Sicherheit".to_string(),
            40 => "Lastmanagement".to_string(),
            50 => "Rollladen / Jalousie".to_string(),
            _ => format!("Wert {}", val),
        },
        "007" => match val {
            1 => "Einfacher Alarm".to_string(),
            2 => "Basis-Alarm".to_string(),
            3 => "Erweiterter Alarm".to_string(),
            _ => format!("Wert {}", val),
        },
        "008" => match val {
            0 => "Deaktiviert (Aus)".to_string(),
            1 => "Aktiviert (Ein)".to_string(),
            2 => "Automatik".to_string(),
            _ => format!("Wert {}", val),
        },
        "011" => match val {
            0 => "Kein Fehler".to_string(),
            1 => "Allgemeiner Gerätefehler".to_string(),
            2 => "Kommunikationsfehler".to_string(),
            3 => "Konfigurationsfehler".to_string(),
            4 => "Hardwarefehler".to_string(),
            5 => "Softwarefehler".to_string(),
            6 => "Nichtflüchtiger Speicher voll".to_string(),
            7 => "Flüchtiger Speicher voll".to_string(),
            8 => "Speicherzuweisung Größe 0".to_string(),
            9 => "CRC-Fehler".to_string(),
            10 => "Watchdog-Reset".to_string(),
            11 => "Ungültiger Opcode".to_string(),
            12 => "Allgemeiner Schutzfehler".to_string(),
            13 => "Maximale Tabellenlänge überschritten".to_string(),
            14 => "Unbekannter Ladebefehl".to_string(),
            15 => "GA-Tabelle unsortiert".to_string(),
            16 => "Ungültige Verbindungsnummer (TSAP)".to_string(),
            17 => "Ungültiges Kommunikationsobjekt (ASAP)".to_string(),
            18 => "KO-Typ überschreitet Max-APDU".to_string(),
            _ => format!("Wert {}", val),
        },
        "012" => match val {
            0 => "Kein Fehler".to_string(),
            1 => "Sensorfehler".to_string(),
            2 => "Prozess-/Reglerfehler".to_string(),
            3 => "Aktorfehler".to_string(),
            4 => "Sonstiger Fehler".to_string(),
            _ => format!("Wert {}", val),
        },
        "013" => match val {
            0 => "Nicht aktiv".to_string(),
            1 => "1 s".to_string(),
            2 => "2 s".to_string(),
            3 => "3 s".to_string(),
            4 => "5 s".to_string(),
            5 => "10 s".to_string(),
            6 => "15 s".to_string(),
            7 => "20 s".to_string(),
            8 => "30 s".to_string(),
            9 => "45 s".to_string(),
            10 => "1 min".to_string(),
            11 => "1,25 min".to_string(),
            12 => "1,5 min".to_string(),
            13 => "2 min".to_string(),
            14 => "2,5 min".to_string(),
            15 => "3 min".to_string(),
            16 => "5 min".to_string(),
            17 => "15 min".to_string(),
            18 => "20 min".to_string(),
            19 => "30 min".to_string(),
            20 => "1 h".to_string(),
            21 => "2 h".to_string(),
            22 => "3 h".to_string(),
            23 => "5 h".to_string(),
            24 => "12 h".to_string(),
            25 => "24 h".to_string(),
            _ => format!("Wert {}", val),
        },
        "014" => match val {
            0 => "Windstille (0 Bft)".to_string(),
            1 => "Leiser Zug (1 Bft)".to_string(),
            2 => "Leichte Brise (2 Bft)".to_string(),
            3 => "Schwache Brise (3 Bft)".to_string(),
            4 => "Mäßige Brise (4 Bft)".to_string(),
            5 => "Frische Brise (5 Bft)".to_string(),
            6 => "Starker Wind (6 Bft)".to_string(),
            7 => "Steifer Wind (7 Bft)".to_string(),
            8 => "Stürmischer Wind (8 Bft)".to_string(),
            9 => "Sturm (9 Bft)".to_string(),
            10 => "Schwerer Sturm (10 Bft)".to_string(),
            11 => "Orkanartiger Sturm (11 Bft)".to_string(),
            12 => "Orkan (12 Bft)".to_string(),
            _ => format!("Wert {}", val),
        },
        "017" => match val {
            0 => "Inaktiv".to_string(),
            1 => "Digitaleingang nicht invertiert".to_string(),
            2 => "Digitaleingang invertiert".to_string(),
            3 => "Analogeingang (0..100 %)".to_string(),
            4 => "Temperatursensor-Eingang".to_string(),
            _ => format!("Wert {}", val),
        },
        "020" => match val {
            1 => "Sensor-Anschluss".to_string(),
            2 => "Regler-Anschluss".to_string(),
            _ => format!("Wert {}", val),
        },
        "021" => match val {
            0 => "Wolkenlos".to_string(),
            1 => "Sonnig".to_string(),
            2 => "Heiter".to_string(),
            3 => "Leicht bewölkt".to_string(),
            4 => "Aufgelockert bewölkt".to_string(),
            5 => "Bewölkt".to_string(),
            8 => "Bedeckt".to_string(),
            9 => "Sicht versperrt".to_string(),
            255 => "Reserviert".to_string(),
            _ => format!("Wert {}", val),
        },
        "022" => match val {
            0 => "Nicht senden".to_string(),
            1 => "Immer senden".to_string(),
            2 => "Bei Änderung während Ausfall senden".to_string(),
            255 => "Reserviert".to_string(),
            _ => format!("Wert {}", val),
        },
        "100" => match val {
            0 => "Auto".to_string(),
            1 => "Öl".to_string(),
            2 => "Gas".to_string(),
            3 => "Festbrennstoff".to_string(),
            _ => format!("Wert {}", val),
        },
        "101" => match val {
            0 => "Reserviert".to_string(),
            1 => "1-stufig".to_string(),
            2 => "2-stufig".to_string(),
            3 => "Modulierend".to_string(),
            _ => format!("Wert {}", val),
        },
        "102" => match val {
            0 => "Auto".to_string(),
            1 => "Komfort".to_string(),
            2 => "Standby".to_string(),
            3 => "Economy".to_string(),
            4 => "Gebäudeschutz".to_string(),
            _ => "Unbekannt".to_string(),
        },
        "103" => match val {
            0 => "Auto".to_string(),
            1 => "Legionellenschutz".to_string(),
            2 => "Normal".to_string(),
            3 => "Reduziert".to_string(),
            4 => "Aus / Frostschutz".to_string(),
            _ => format!("Wert {}", val),
        },
        "104" => match val {
            0 => "Keine".to_string(),
            1 => "Verschiebbare Lastpriorität".to_string(),
            2 => "Absolute Lastpriorität".to_string(),
            _ => format!("Wert {}", val),
        },
        "105" => match val {
            0 => "Auto".to_string(),
            1 => "Heizen".to_string(),
            2 => "Morgen-Aufheizen".to_string(),
            3 => "Kühlen".to_string(),
            4 => "Nachtauskühlung".to_string(),
            5 => "Vorkühlen".to_string(),
            6 => "Aus".to_string(),
            7 => "Test".to_string(),
            8 => "Notheizen".to_string(),
            9 => "Nur Lüfter".to_string(),
            10 => "Freie Kühlung".to_string(),
            11 => "Eisschutz".to_string(),
            12 => "Maximalheizen".to_string(),
            13 => "Sparmodus Heizen/Kühlen".to_string(),
            14 => "Entfeuchten".to_string(),
            15 => "Kalibriermodus".to_string(),
            16 => "Notkühlen".to_string(),
            17 => "Notdampf".to_string(),
            20 => "Kein Bedarf".to_string(),
            _ => format!("Wert {}", val),
        },
        "106" => match val {
            0 => "Normal".to_string(),
            1 => "Notbetrieb Druck".to_string(),
            2 => "Notbetrieb Entlastung".to_string(),
            3 => "Notbetrieb Spülen".to_string(),
            4 => "Not-Aus".to_string(),
            5 => "Brandfall".to_string(),
            _ => format!("Wert {}", val),
        },
        "107" => match val {
            0 => "Auto".to_string(),
            1 => "Nur Kühlen".to_string(),
            2 => "Nur Heizen".to_string(),
            _ => format!("Wert {}", val),
        },
        "108" => match val {
            1 => "Heizen Stufe A".to_string(),
            2 => "Heizen Stufe B".to_string(),
            3 => "Kühlen Stufe A".to_string(),
            4 => "Kühlen Stufe B".to_string(),
            5 => "Heizen/Kühlen (Changeover)".to_string(),
            _ => format!("Wert {}", val),
        },
        "109" => match val {
            1 => "Frischluft".to_string(),
            2 => "Zuluft".to_string(),
            3 => "Abluft".to_string(),
            4 => "Fortluft".to_string(),
            _ => format!("Wert {}", val),
        },
        "110" => match val {
            1 => "Heizstufe A Ein/Aus".to_string(),
            2 => "Heizstufe A Stetig".to_string(),
            3 => "Heizstufe B Stetig".to_string(),
            _ => format!("Wert {}", val),
        },
        "111" => match val {
            0 => "Aus".to_string(),
            1 => "Dauerbetrieb".to_string(),
            2 => "Intervallbetrieb".to_string(),
            _ => format!("Wert {}", val),
        },
        "113" => match val {
            0 => "Normal-Sollwert".to_string(),
            1 => "Alternativ-Sollwert".to_string(),
            2 => "Gebäudeschutz-Sollwert".to_string(),
            _ => format!("Wert {}", val),
        },
        "114" => match val {
            0 => "Anderes Gerät".to_string(),
            1 => "Ölzähler".to_string(),
            2 => "Stromzähler".to_string(),
            3 => "Gaszähler".to_string(),
            4 => "Wärmezähler".to_string(),
            5 => "Dampfzähler".to_string(),
            6 => "Warmwasserzähler".to_string(),
            7 => "Wasserzähler".to_string(),
            8 => "Heizkostenverteiler".to_string(),
            10 => "Kältezähler (Ausgang)".to_string(),
            11 => "Kältezähler (Eingang)".to_string(),
            12 => "Wärmezähler (Eingang)".to_string(),
            13 => "Wärme/Kälte kombiniert".to_string(),
            32 => "Leistungsschalter (Strom)".to_string(),
            33 => "Ventil (Gas/Wasser)".to_string(),
            40 => "Abwasserzähler".to_string(),
            41 => "Abfall".to_string(),
            255 => "Ungültig".to_string(),
            _ => format!("Wert {}", val),
        },
        "115" => match val {
            0 => "Inaktiv".to_string(),
            1 => "Befeuchten".to_string(),
            2 => "Entfeuchten".to_string(),
            3 | 255 => "Reserviert".to_string(),
            _ => format!("Wert {}", val),
        },
        "116" => match val {
            0 => "Deaktiviert".to_string(),
            1 => "Stufe A freigeben".to_string(),
            2 => "Stufe B freigeben".to_string(),
            3 => "Beide Stufen freigeben".to_string(),
            _ => format!("Wert {}", val),
        },
        "120" => match val {
            1 => "Luftklappe".to_string(),
            2 => "VAV (Volumenstromregler)".to_string(),
            _ => format!("Wert {}", val),
        },
        "121" => match val {
            0 => "Ersatzwert".to_string(),
            1 => "Letzten Zustand halten".to_string(),
            _ => format!("Wert {}", val),
        },
        "122" => match val {
            0 => "Position unverändert".to_string(),
            1 => "Einmalig schließen".to_string(),
            2 => "Einmalig öffnen".to_string(),
            _ => format!("Wert {}", val),
        },
        "600" | "601" => match val {
            0 => "Aus".to_string(),
            1 => "Ein".to_string(),
            2 => "Keine Änderung".to_string(),
            3 => "Parameterwert".to_string(),
            4 => if sub == "600" { "Speicherwert".to_string() } else { "Letzter Wert".to_string() },
            5 if sub == "600" => "Aktualisierter Wert".to_string(),
            6 if sub == "600" => "Wert vor Sperre".to_string(),
            _ => format!("Wert {}", val),
        },
        "602" => match val {
            0 => "0 s (kein Fading)".to_string(),
            1 => "0,7 s".to_string(),
            2 => "1,0 s".to_string(),
            3 => "1,4 s".to_string(),
            4 => "2,0 s".to_string(),
            5 => "2,8 s".to_string(),
            6 => "4,0 s".to_string(),
            7 => "5,7 s".to_string(),
            8 => "8,0 s".to_string(),
            9 => "11,3 s".to_string(),
            10 => "16,0 s".to_string(),
            11 => "22,6 s".to_string(),
            12 => "32,0 s".to_string(),
            13 => "45,3 s".to_string(),
            14 => "64,0 s".to_string(),
            15 => "90,5 s".to_string(),
            _ => format!("Wert {}", val),
        },
        "603" => match val {
            0 => "Blinken aus".to_string(),
            1 => "Blinken ohne Quittierung".to_string(),
            2 => "Blinken mit Quittierung".to_string(),
            _ => format!("Wert {}", val),
        },
        "604" | "804" => match val {
            0 => "Automatik".to_string(),
            1 => "Manuell".to_string(),
            _ => format!("Wert {}", val),
        },
        "605" => match val {
            1 => "1-Taster-Modus".to_string(),
            2 => "2-Taster-Modus".to_string(),
            _ => format!("Wert {}", val),
        },
        "606" => match val {
            0 => "Inaktiv".to_string(),
            1 => "Aus senden".to_string(),
            2 => "Ein senden".to_string(),
            3 => "Umschalten (Invertiert)".to_string(),
            _ => format!("Wert {}", val),
        },
        "607" => match val {
            1 => "1-Taster Umschalten".to_string(),
            2 => "1-Taster Ein / Heller".to_string(),
            3 => "1-Taster Aus / Dunkler".to_string(),
            4 => "2-Taster-Modus".to_string(),
            _ => format!("Wert {}", val),
        },
        "608" => match val {
            0 => "Letzter Istwert".to_string(),
            1 => "Parameterwert".to_string(),
            2 => "Letzter Sollwert".to_string(),
            _ => format!("Wert {}", val),
        },
        "609" | "610" => match val {
            0 => if sub == "609" { "Automatisch".to_string() } else { "Undefiniert".to_string() },
            1 => "Phasenanschnitt (induktiv)".to_string(),
            2 => "Phasenabschnitt (kapazitiv)".to_string(),
            3 => if sub == "609" { "Schaltbetrieb".to_string() } else { "Erkennung fehlgeschlagen".to_string() },
            4 => if sub == "609" { "Einmalig automatisch".to_string() } else { "Kalibrierung ausstehend".to_string() },
            5 => "CFL Anschnitt".to_string(),
            6 => "CFL Abschnitt".to_string(),
            7 => "LED Anschnitt".to_string(),
            8 => "LED Abschnitt".to_string(),
            255 => if sub == "609" { "Reserviert".to_string() } else { "Erkennung fehlgeschlagen".to_string() },
            _ => format!("Wert {}", val),
        },
        "611" => match val {
            1 => "Funktionstest (FT) starten".to_string(),
            2 => "Dauertest (DT) starten".to_string(),
            3 => "Teildauertest (PDT) starten".to_string(),
            4 => "Test stoppen".to_string(),
            5 => "FT-Fertig-Flag zurücksetzen".to_string(),
            6 => "DT-Fertig-Flag zurücksetzen".to_string(),
            _ => format!("Wert {}", val),
        },
        "612" => match val {
            0 => "Werkseinstellungen wiederherstellen".to_string(),
            1 => "In Ruhemodus wechseln".to_string(),
            2 => "In Sperrmodus wechseln".to_string(),
            3 => "Wiedereinschalten / Sperre zurücksetzen".to_string(),
            4 => "Lampenbetriebszeit zurücksetzen".to_string(),
            _ => format!("Wert {}", val),
        },
        "613" => match val {
            0 => "Reserviert".to_string(),
            1 => "Konverterstatus anfordern".to_string(),
            2 => "Testergebnis anfordern".to_string(),
            3 => "Batterieinfo anfordern".to_string(),
            4 => "FT-Info anfordern".to_string(),
            5 => "DT-Info anfordern".to_string(),
            6 => "PDT-Info anfordern".to_string(),
            7 => "Konverterinfo anfordern".to_string(),
            8 => "Feste Konverterinfo anfordern".to_string(),
            _ => format!("Wert {}", val),
        },
        "801" | "802" => match val {
            0 => "Auf".to_string(),
            1 => "Ab".to_string(),
            2 => "Keine Änderung".to_string(),
            3 => "Parameterwert".to_string(),
            4 => "Stop".to_string(),
            5 if sub == "802" => "Aktualisierter Wert".to_string(),
            6 if sub == "802" => "Wert vor Sperre".to_string(),
            _ => format!("Wert {}", val),
        },
        "803" => match val {
            1 => "1-Taster-Modus".to_string(),
            2 => "1-Taster Auf / Schritt Auf".to_string(),
            3 => "1-Taster Ab / Schritt Ab".to_string(),
            4 => "2-Taster-Modus".to_string(),
            _ => format!("Wert {}", val),
        },
        "1000" => match val {
            0 => "Data Link Layer".to_string(),
            1 => "Data Link Layer Busmonitor".to_string(),
            2 => "Data Link Layer Raw Frames".to_string(),
            6 => "cEMI Transport Layer".to_string(),
            255 => "Kein Layer".to_string(),
            _ => format!("Wert {}", val),
        },
        "1001" => match val {
            1 => "PL Domain-Adresse".to_string(),
            2 => "RF Control & Seriennummer/DoA".to_string(),
            3 => "Busmonitor-Fehlerflags".to_string(),
            4 => "Relativer Zeitstempel".to_string(),
            5 => "Zeitverzögerung".to_string(),
            6 => "Erweiterter Zeitstempel".to_string(),
            7 => "BiBat-Information".to_string(),
            _ => format!("Wert {}", val),
        },
        "1002" => match val {
            0 => "Asynchron".to_string(),
            1 => "Asynchron + BiBat Master".to_string(),
            2 => "Asynchron + BiBat Slave".to_string(),
            _ => format!("Wert {}", val),
        },
        "1003" => match val {
            0 => "Kein Filter".to_string(),
            1 => "Filter nach Domain-Adresse".to_string(),
            2 => "Filter nach KNX-Seriennummer".to_string(),
            3 => "Filter nach Domain & Seriennummer".to_string(),
            _ => format!("Wert {}", val),
        },
        "1004" => match val {
            0 => "KNX TP1".to_string(),
            1 => "KNX PL110".to_string(),
            2 => "KNX RF".to_string(),
            5 => "KNX IP".to_string(),
            _ => format!("Wert {}", val),
        },
        "1005" => match val {
            1 => "Standardfunktion".to_string(),
            2 => "EIN".to_string(),
            3 => "AUS".to_string(),
            4 => "Umschalten".to_string(),
            5 => "Dimmen Auf/Ab".to_string(),
            6 => "Dimmen Heller".to_string(),
            7 => "Dimmen Dunkler".to_string(),
            8 => "Ein / Aus".to_string(),
            9 => "Treppenlicht Ein/Aus".to_string(),
            10 => "Zwangsführung Ein".to_string(),
            11 => "Zwangsführung Aus".to_string(),
            12 => "Jalousie Auf".to_string(),
            13 => "Jalousie Ab".to_string(),
            14 => "Jalousie Auf/Ab".to_string(),
            16 => "Zwangsführung Auf".to_string(),
            17 => "Zwangsführung Ab".to_string(),
            18 => "Windalarm".to_string(),
            19 => "Regenalarm".to_string(),
            20 => "HVAC Komfort/Economy".to_string(),
            21 => "HVAC Komfort/-".to_string(),
            22 => "HVAC Economy/-".to_string(),
            23 => "HVAC Schutz/Auto".to_string(),
            24 => "Jalousie Stop".to_string(),
            _ => format!("Funktion {}", val),
        },
        "1200" => match val {
            0 => "Geschlossen".to_string(),
            1 => "Offen".to_string(),
            2 => "Freigegeben".to_string(),
            255 => "Ungültig".to_string(),
            _ => format!("Wert {}", val),
        },
        "1202" => match val {
            0 => "Unbekannt".to_string(),
            1 => "Temperaturkompensiert".to_string(),
            2 => "Normzustand".to_string(),
            3 => "Messzustand".to_string(),
            _ => format!("Wert {}", val),
        },
        "1203" => match val {
            0 => "Geschlossen".to_string(),
            1 => "Offen (Überlast)".to_string(),
            2 => "Offen (Überspannung)".to_string(),
            3 => "Offen (Lastabwurf)".to_string(),
            4 => "Offen (PLC/Euridis-Befehl)".to_string(),
            5 => "Offen (Übertemperatur > Imax)".to_string(),
            6 => "Offen (Übertemperatur < Imax)".to_string(),
            _ => format!("Wert {}", val),
        },
        "1204" => match val {
            0 => "Deaktiviert".to_string(),
            1 => "Aktiv (ohne Sicherheit)".to_string(),
            2 => "Aktiv (mit Sicherheit)".to_string(),
            _ => format!("Wert {}", val),
        },
        "1205" => match val {
            0 => "Neu / Entsperrt (Nicht assoziiert)".to_string(),
            1 => "Neu / Gesperrt (Assoziiert)".to_string(),
            2 => "Registriert".to_string(),
            _ => format!("Wert {}", val),
        },
        "1206" => match val {
            0 => "Keine Vorankündigung".to_string(),
            1 => "Vorankündigung PE1 aktiv".to_string(),
            2 => "Vorankündigung PE2 aktiv".to_string(),
            3 => "Vorankündigung PE3 aktiv".to_string(),
            _ => format!("Wert {}", val),
        },
        "1207" => match val {
            0 => "Kein Lastspitzen-Ereignis".to_string(),
            1 => "PE1 aktiv".to_string(),
            2 => "PE2 aktiv".to_string(),
            3 => "PE3 aktiv".to_string(),
            _ => format!("Wert {}", val),
        },
        "1208" => match val {
            0 => "Historisch".to_string(),
            1 => "Standard".to_string(),
            _ => format!("Wert {}", val),
        },
        "1209" => match val {
            0 => "Keine".to_string(),
            1 => "Historisch 1-phasig".to_string(),
            2 => "Historisch 3-phasig".to_string(),
            3 => "Standard 1-phasig".to_string(),
            4 => "Standard 3-phasig".to_string(),
            _ => format!("Wert {}", val),
        },
        _ => format!("Wert {}", val),
    }
}

fn collect_bits_u32(val: u32, labels: &[(u8, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for &(bit, name) in labels {
        if (val >> bit) & 1 == 1 {
            out.push((*name).to_string());
        }
    }
    out
}

fn decode_dpt21(sub: &str, b: u8) -> String {
    match sub {
        "001" => {
            if b == 0 {
                return "OK (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Außer Betrieb"),
                (1, "Fehler"),
                (2, "Überschrieben"),
                (3, "Alarm"),
                (4, "Alarm unquittiert"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "002" => {
            if b == 0 {
                return "Normal (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "App gestoppt"),
                (1, "Eigene IA empfangen"),
                (2, "Verify-Modus"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "100" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            collect_bits_u32(b as u32, &[
                (0, "ForceRequest"),
                (1, "Schutz"),
                (2, "Überversorgung"),
                (3, "Nachlauf"),
                (4, "WW Normal"),
                (5, "WW Legionellen"),
                (6, "Raum Komfort"),
                (7, "Raum Max"),
            ])
            .join(", ")
        }
        "101" => if (b & 0x01) != 0 { "Kühlanforderung".to_string() } else { "Keine (0x00)".to_string() },
        "102" => {
            if b == 0 {
                return "OK (0x00)".to_string();
            }
            collect_bits_u32(b as u32, &[
                (0, "Fehler"),
                (1, "Eco"),
                (2, "Vorlaufgrenze"),
                (3, "Rücklaufgrenze"),
                (4, "Morgen-Boost"),
                (5, "Start-Optimierung"),
                (6, "Stopp-Optimierung"),
                (7, "Sommerbetrieb"),
            ])
            .join(", ")
        }
        "103" => {
            if b == 0 {
                return "OK (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Fehler"),
                (1, "Solarladung aktiv"),
                (2, "Solarertrag ausreichend"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "104" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[(0, "Öl"), (1, "Gas"), (2, "Festbrennstoff")]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "105" => if (b & 0x01) != 0 { "Fehler".to_string() } else { "OK (0x00)".to_string() },
        "106" => {
            if b == 0 {
                return "OK (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Fehler"),
                (1, "Lüfter aktiv"),
                (2, "Heizen"),
                (3, "Kühlen"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "107" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Fenster offen"),
                (1, "Präsenz"),
                (2, "Komforttaste"),
                (3, "Komfortverlängerung"),
                (4, "HVAC-Modus"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "601" => {
            if b == 0 {
                return "OK (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Lasterkennungsfehler"),
                (1, "Unterspannung"),
                (2, "Überstrom"),
                (3, "Unterlast"),
                (4, "Last defekt"),
                (5, "Lampenfehler"),
                (6, "Übertemperatur"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "1000" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "Asynchron"),
                (1, "BiBat Master"),
                (2, "BiBat Slave"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "1001" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let flags = collect_bits_u32(b as u32, &[
                (0, "DoA + KNX SN"),
                (1, "KNX SN"),
                (2, "DoA"),
            ]);
            if flags.is_empty() { format!("0x{:02X}", b) } else { flags.join(", ") }
        }
        "1002" => if (b & 0x01) != 0 { "Sicherheitsfehler".to_string() } else { "OK (0x00)".to_string() },
        "1010" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let channels: Vec<String> = (0..8)
                .filter(|&i| (b >> i) & 1 == 1)
                .map(|i| format!("Kanal {}", i + 1))
                .collect();
            channels.join(", ")
        }
        "1200" => {
            if b == 0 {
                return "Keine (0x00)".to_string();
            }
            let contacts: Vec<String> = (0..8)
                .filter(|&i| (b >> i) & 1 == 1)
                .map(|i| format!("Kontakt {}", i + 1))
                .collect();
            contacts.join(", ")
        }
        "1201" => {
            if (b & 0x07) == 0 {
                return "Keine Phase (0x00)".to_string();
            }
            collect_bits_u32((b & 0x07) as u32, &[
                (0, "Phase 1"),
                (1, "Phase 2"),
                (2, "Phase 3"),
            ])
            .join(", ")
        }
        _ => if b == 0 { "Keine (0x00)".to_string() } else { format!("0x{:02X}", b) },
    }
}

fn decode_dpt22(sub: &str, v: u16) -> String {
    if v == 0 {
        return "Keine (0x0000)".to_string();
    }
    match sub {
        "100" => {
            let flags = collect_bits_u32(v as u32, &[
                (0, "Fehler"),
                (1, "WW-Ladung aktiv"),
                (2, "Legionellenschutz aktiv"),
                (3, "WW-Push aktiv"),
                (4, "Fremdenergie aktiv"),
                (5, "Nur Solar"),
                (6, "Solar-Unterstützung"),
                (7, "Temp-Optimierung"),
            ]);
            if flags.is_empty() { format!("0x{:04X}", v) } else { flags.join(", ") }
        }
        "101" => {
            let flags = collect_bits_u32(v as u32, &[
                (0, "Fehler"),
                (1, "Eco Heizen"),
                (2, "Vorlaufgrenze"),
                (3, "Rücklaufgrenze"),
                (4, "Morgen-Boost"),
                (5, "Start-Opt."),
                (6, "Stopp-Opt."),
                (7, "Heizen gesperrt"),
                (8, "Heizen"),
                (9, "Eco Kühlen"),
                (10, "Vorkühlen"),
                (11, "Kühlen gesperrt"),
                (12, "Taupunkt-Alarm"),
                (13, "Frostalarm"),
                (14, "Überhitzungsalarm"),
            ]);
            if flags.is_empty() { format!("0x{:04X}", v) } else { flags.join(", ") }
        }
        "102" => {
            let flags = collect_bits_u32(v as u32, &[
                (0, "Ventilposition"),
                (1, "Kurzschluss"),
                (2, "Überlast"),
                (3, "Ventilspülung"),
                (4, "Servicemodus"),
                (5, "Handbetrieb"),
                (6, "Zwangsposition"),
                (7, "Gesperrt"),
                (8, "Kalibriermodus"),
            ]);
            if flags.is_empty() { format!("0x{:04X}", v) } else { flags.join(", ") }
        }
        "103" => {
            let flags = collect_bits_u32(v as u32, &[
                (0, "Störung"),
                (1, "Modus aktiv"),
                (2, "Taupunkt-Status"),
                (3, "Frostalarm"),
                (4, "Überhitzungsalarm"),
                (5, "Regler inaktiv"),
                (6, "2. Stufe"),
                (7, "Heizen aktiv"),
                (8, "Kühlen aktiv"),
            ]);
            if flags.is_empty() { format!("0x{:04X}", v) } else { flags.join(", ") }
        }
        "1000" => {
            let flags = collect_bits_u32(v as u32, &[
                (1, "TP1"),
                (2, "PL110"),
                (4, "RF"),
                (5, "KNX IP"),
            ]);
            if flags.is_empty() { format!("0x{:04X}", v) } else { flags.join(", ") }
        }
        "1010" => {
            let channels: Vec<String> = (0..16)
                .filter(|&i| (v >> i) & 1 == 1)
                .map(|i| format!("Kanal {}", i + 1))
                .collect();
            channels.join(", ")
        }
        _ => format!("0x{:04X}", v),
    }
}

fn format_z8_suffix(z8: u8) -> String {
    if z8 == 0 {
        return String::new();
    }
    let flags = collect_bits_u32(z8 as u32, &[
        (0, "Außer Betrieb"),
        (1, "Fehler"),
        (2, "Überschrieben"),
        (3, "Alarm"),
        (4, "Unquittiert"),
    ]);
    if flags.is_empty() {
        format!(" [Z8: 0x{:02X}]", z8)
    } else {
        format!(" [{}]", flags.join(", "))
    }
}

fn format_rel_step_control(b: u8) -> String {
    let dir = (b & 0x08) != 0;
    let step = b & 0x07;
    if step == 0 {
        "Stop".to_string()
    } else if dir {
        format!("+{}", step)
    } else {
        format!("-{}", step)
    }
}

fn decode_dpt2xx(norm: &str, main: &str, sub: &str, payload: &[u8]) -> Option<String> {
    let out = match main {
        "200" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let val = payload[0] & 0x01;
            let label = match sub {
                "100" => format_dpt1_label("100", val),
                _ => format_dpt1_label("006", val),
            };
            format!("{}{}", label, format_z8_suffix(payload[1]))
        }
        "201" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let enum_sub = match sub {
                "100" => "102",
                "102" => "103",
                "104" => "105",
                "105" => "116",
                "107" => "002",
                "108" => "003",
                "109" => "106",
                _ => sub,
            };
            format!("{}{}", decode_dpt20_enum(enum_sub, payload[0]), format_z8_suffix(payload[1]))
        }
        "202" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let val = payload[0];
            let unit = exact_dpt_unit(norm);
            let z = format_z8_suffix(payload[1]);
            if unit.is_empty() {
                format!("{}{}", val, z)
            } else {
                format!("{} {}{}", val, unit, z)
            }
        }
        "203" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let raw = u16::from_be_bytes([payload[0], payload[1]]);
            let z = format_z8_suffix(payload[2]);
            let val_str = match sub {
                "003" => format!("{} ms", raw as u32 * 10),
                "004" => format!("{} ms", raw as u32 * 100),
                "011" => format!("{:.2} l/h", raw as f64 * 0.01),
                "013" => format!("{:.2} µA", raw as f64 * 0.01),
                "015" => format!("{:.2} mbar", raw as f64 * 0.05),
                "017" => format!("{:.2} %", raw as f64 * 0.01),
                "101" => format!("{:.2} m/s", raw as f64 * 0.01),
                "102" => format!("{:.2} W/m²", raw as f64 * 0.05),
                _ => {
                    let unit = exact_dpt_unit(norm);
                    if unit.is_empty() {
                        format!("{}", raw)
                    } else {
                        format!("{} {}", raw, unit)
                    }
                }
            };
            format!("{}{}", val_str, z)
        }
        "204" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            format!("{}{}", payload[0] as i8, format_z8_suffix(payload[1]))
        }
        "205" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let raw = i16::from_be_bytes([payload[0], payload[1]]);
            let z = format_z8_suffix(payload[2]);
            let val_str = match sub {
                "003" => format!("{} ms", raw as i32 * 10),
                "004" => format!("{} ms", raw as i32 * 100),
                "017" => format!("{:.2} %", raw as f64 * 0.01),
                "100" => format!("{:.2} °C", raw as f64 * 0.02),
                "101" => format!("{:.2} K", raw as f64 * 0.02),
                _ => {
                    let unit = exact_dpt_unit(norm);
                    if unit.is_empty() {
                        format!("{}", raw)
                    } else {
                        format!("{} {}", raw, unit)
                    }
                }
            };
            format!("{}{}", val_str, z)
        }
        "206" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let delay = u16::from_be_bytes([payload[0], payload[1]]);
            let mode_sub = match sub {
                "100" => "102",
                "102" => "103",
                "104" => "003",
                "105" => "002",
                _ => sub,
            };
            let mode_str = if payload[2] == 0 && (sub == "100" || sub == "102") {
                "Undefiniert".to_string()
            } else {
                decode_dpt20_enum(mode_sub, payload[2])
            };
            format!("{} ({} min)", mode_str, delay)
        }
        "207" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let raw_val = payload[0];
            let attr = payload[1];
            match sub {
                "600" => {
                    let valid = (attr & 0x01) != 0;
                    let level_str = if valid {
                        let pct = (raw_val as f64 * 100.0 / 255.0).round() as u8;
                        format!("{} %", pct)
                    } else {
                        "–".to_string()
                    };
                    let flags = collect_bits_u32(attr as u32, &[
                        (1, "Gesperrt"),
                        (2, "Zwangsgeführt"),
                        (3, "Nachtbetrieb"),
                        (4, "Treppenlicht"),
                        (5, "Dimmen"),
                        (6, "Handbedienung"),
                        (7, "Fehler"),
                    ]);
                    if flags.is_empty() {
                        level_str
                    } else {
                        format!("{} [{}]", level_str, flags.join(", "))
                    }
                }
                "100" | "101" | "104" => {
                    let valid = (attr & 0x01) != 0;
                    let val_str = if valid { format!("{} %", raw_val) } else { "–".to_string() };
                    let flags = match sub {
                        "100" => collect_bits_u32(attr as u32, &[(1, "Fehler"), (2, "Stufe 1"), (3, "Stufe 2")]),
                        "101" => collect_bits_u32(attr as u32, &[(1, "Kritisch")]),
                        _ => collect_bits_u32(attr as u32, &[(1, "Abs. Prio"), (2, "Versch. Prio"), (3, "Notbedarf")]),
                    };
                    if flags.is_empty() { val_str } else { format!("{} [{}]", val_str, flags.join(", ")) }
                }
                "102" => {
                    let flags = collect_bits_u32(attr as u32, &[(0, "Stufe 1"), (1, "Stufe 2")]);
                    if flags.is_empty() { format!("{} %", raw_val) } else { format!("{} % [{}]", raw_val, flags.join(", ")) }
                }
                "105" => {
                    let flags = collect_bits_u32(attr as u32, &[
                        (0, "Fehler"),
                        (1, "Handbetrieb"),
                        (2, "Kalibrierung"),
                        (3, "Ventilspülung"),
                        (4, "Synchronisation"),
                    ]);
                    if flags.is_empty() { format!("{} %", raw_val) } else { format!("{} % [{}]", raw_val, flags.join(", ")) }
                }
                _ => format!("{} % [0x{:02X}]", raw_val, attr),
            }
        }
        "209" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let temp = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let attr = payload[2];
            let valid = (attr & 0x01) != 0;
            let t_str = if valid { format!("{:.2} °C", temp) } else { "– °C".to_string() };
            let flags = match sub {
                "100" => collect_bits_u32(attr as u32, &[(1, "Fehler"), (2, "Sommerbetrieb"), (3, "Dauer-Aus"), (4, "Keine Wärme")]),
                "101" => collect_bits_u32(attr as u32, &[(1, "Abs. Prio"), (2, "Versch. Prio"), (3, "Notbedarf")]),
                "102" => collect_bits_u32(attr as u32, &[(1, "Fehler"), (2, "Dauer-Aus"), (3, "Keine Kälte")]),
                "103" => collect_bits_u32(attr as u32, &[(1, "Fehler"), (2, "Regler aktiv")]),
                _ => vec![],
            };
            if flags.is_empty() { t_str } else { format!("{} [{}]", t_str, flags.join(", ")) }
        }
        "210" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let temp = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let attr = u16::from_be_bytes([payload[2], payload[3]]);
            let t_str = if (attr & 0x0001) != 0 { format!("{:.2} °C", temp) } else { "– °C".to_string() };
            let flags = collect_bits_u32(attr as u32, &[
                (1, "Abs. Prio"), (2, "Versch. Prio"), (3, "MaxTemp"), (4, "MinTemp"),
                (5, "WW"), (6, "Raum"), (7, "Lüftung"), (8, "Zusatz"),
                (9, "Pumpe"), (10, "Notbedarf"), (11, "Legionellen"),
            ]);
            if flags.is_empty() { t_str } else { format!("{} [{}]", t_str, flags.join(", ")) }
        }
        "211" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            format!("{} % ({})", payload[0], decode_dpt20_enum("105", payload[1]))
        }
        "212" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let unit = if sub == "100" { "K" } else { "°C" };
            let v1 = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let v2 = i16::from_be_bytes([payload[2], payload[3]]) as f64 * 0.02;
            let v3 = i16::from_be_bytes([payload[4], payload[5]]) as f64 * 0.02;
            format!("Komfort {:.2} {} / Standby {:.2} {} / Eco {:.2} {}", v1, unit, v2, unit, v3, unit)
        }
        "213" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let unit = if sub == "102" { "K" } else { "°C" };
            let v1 = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let v2 = i16::from_be_bytes([payload[2], payload[3]]) as f64 * 0.02;
            let v3 = i16::from_be_bytes([payload[4], payload[5]]) as f64 * 0.02;
            let v4 = i16::from_be_bytes([payload[6], payload[7]]) as f64 * 0.02;
            if sub == "101" {
                format!("Legio {:.2} {} / Normal {:.2} {} / Red. {:.2} {} / Schutz {:.2} {}", v1, unit, v2, unit, v3, unit, v4, unit)
            } else {
                format!("Komfort {:.2} {} / Standby {:.2} {} / Eco {:.2} {} / Schutz {:.2} {}", v1, unit, v2, unit, v3, unit, v4, unit)
            }
        }
        "214" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let temp = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let limit = payload[2];
            let attr = payload[3];
            let t_str = if (attr & 0x01) != 0 { format!("{:.2} °C", temp) } else { "– °C".to_string() };
            let flags = collect_bits_u32(attr as u32, &[
                (1, "Stufe 1"), (2, "Stufe 1 Zwang"), (3, "Stufe 2"), (4, "Stufe 2 Zwang"), (5, "Pumpe"),
            ]);
            if flags.is_empty() {
                format!("{}, Limit {} %", t_str, limit)
            } else {
                format!("{}, Limit {} % [{}]", t_str, limit, flags.join(", "))
            }
        }
        "215" => {
            if payload.len() < 5 {
                return Some(format_hex(payload));
            }
            let temp = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let power = payload[2];
            let attr = u16::from_be_bytes([payload[3], payload[4]]);
            let t_str = if (attr & 0x01) != 0 { format!("{:.2} °C", temp) } else { "– °C".to_string() };
            let p_str = if (attr & 0x02) != 0 { format!("{} %", power) } else { "– %".to_string() };
            let flags = collect_bits_u32(attr as u32, &[
                (2, "Fehler"), (3, "Sommer"), (4, "Dauer-Aus"), (5, "Keine Leistung"),
                (6, "Stufe 1"), (7, "Stufe 2"),
            ]);
            if flags.is_empty() {
                format!("{}, {}", t_str, p_str)
            } else {
                format!("{}, {} [{}]", t_str, p_str, flags.join(", "))
            }
        }
        "216" => {
            if payload.len() < 5 {
                return Some(format_hex(payload));
            }
            let p_nom = u16::from_be_bytes([payload[0], payload[1]]);
            let stage_lim = payload[2];
            let burner = decode_dpt20_enum("101", payload[3]);
            let fuel = decode_dpt21("104", payload[4]);
            format!("{} kW (Limit {} %, {}, {})", p_nom, stage_lim, burner, fuel)
        }
        "217" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let raw = u16::from_be_bytes([payload[0], payload[1]]);
            format!("v{}.{}.{}", (raw >> 11) & 0x1F, (raw >> 6) & 0x1F, raw & 0x3F)
        }
        "218" => {
            if payload.len() < 5 {
                return Some(format_hex(payload));
            }
            let val = i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let unit = exact_dpt_unit(norm);
            format!("{} {}{}", val, unit, format_z8_suffix(payload[4]))
        }
        "219" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let log_no = payload[0];
            let prio = decode_dpt20_enum("004", payload[1]);
            let area = decode_dpt20_enum("006", payload[2]);
            let err_cls = decode_dpt20_enum("011", payload[3]);
            let status = payload[4];
            let alarm = payload[5];
            format!("Log {}: {} ({}, {}) [Status 0x{:02X}, Alarm 0x{:02X}]", log_no, prio, area, err_cls, status, alarm)
        }
        "220" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let delay = u16::from_be_bytes([payload[0], payload[1]]);
            let temp = i16::from_be_bytes([payload[2], payload[3]]) as f64 * 0.02;
            if delay == 0 {
                "Nicht verfügbar".to_string()
            } else {
                format!("{:.2} °C (in {} min)", temp, delay)
            }
        }
        "221" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let mfg = u16::from_be_bytes([payload[0], payload[1]]);
            let serial = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
            format!("{:04X}:{:08X}", mfg, serial)
        }
        "222" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let unit = if sub == "101" { "K" } else { "°C" };
            let fmt_f16 = |b0: u8, b1: u8| -> String {
                let v = crate::knxnet_ip::decode_knx_float2([b0, b1]);
                if v.is_nan() { "–".to_string() } else { format!("{:.1} {}", v, unit) }
            };
            format!(
                "Komfort {} / Standby {} / Eco {}",
                fmt_f16(payload[0], payload[1]),
                fmt_f16(payload[2], payload[3]),
                fmt_f16(payload[4], payload[5])
            )
        }
        "223" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let dem = payload[0] as i8;
            let contr = decode_dpt20_enum("105", payload[1]);
            let emerg = decode_dpt20_enum("106", payload[2]);
            format!("{} % ({}, {})", dem, contr, emerg)
        }
        "224" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let cool = i16::from_be_bytes([payload[0], payload[1]]) as f64 * 0.02;
            let heat = i16::from_be_bytes([payload[2], payload[3]]) as f64 * 0.02;
            let contr = decode_dpt20_enum("105", payload[4]);
            let emerg = decode_dpt20_enum("106", payload[5]);
            format!("Kühlen {:.2} °C / Heizen {:.2} °C ({}, {})", cool, heat, contr, emerg)
        }
        "225" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let u16_val = u16::from_be_bytes([payload[0], payload[1]]);
            let u8_val = payload[2];
            if sub == "003" {
                if u16_val == 0 && u8_val == 0 {
                    "Unspezifiziert".to_string()
                } else {
                    format!("Tarif {} (in {} min)", u8_val, u16_val)
                }
            } else {
                let pct = (u8_val as f64 * 100.0 / 255.0).round() as u8;
                if sub == "001" {
                    format!("{} % ({:.1} s)", pct, u16_val as f64 * 0.1)
                } else {
                    format!("{} % ({} ms)", pct, u16_val)
                }
            }
        }
        "228" => {
            if payload.is_empty() {
                return Some("–".to_string());
            }
            let prio = (payload[0] >> 3) & 0x1F;
            let size = payload[0] & 0x07;
            format!("Prio {}, Größe {}", prio, size)
        }
        "229" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let val = i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let vif = payload[4];
            let status = payload[5];
            let (scale, unit) = match vif {
                0 => (0.001, "Wh"),
                1 => (0.01, "Wh"),
                2 => (0.1, "Wh"),
                3 => (1.0, "Wh"),
                4 => (10.0, "Wh"),
                5 => (100.0, "Wh"),
                6 => (1000.0, "Wh"),
                7 => (10000.0, "Wh"),
                8 => (0.001, "kJ"),
                9 => (0.01, "kJ"),
                10 => (0.1, "kJ"),
                11 => (1.0, "kJ"),
                16..=19 => (10f64.powi(vif as i32 - 19), "l"),
                24..=27 => (10f64.powi(vif as i32 - 27), "kg"),
                40..=43 => (10f64.powi(vif as i32 - 43), "W"),
                128 => (0.1, "MWh"),
                129 => (1.0, "MWh"),
                _ => (1.0, ""),
            };
            let z = format_z8_suffix(status);
            if unit.is_empty() {
                format!("{} (VIF {}){}", val, vif, z)
            } else if (scale - 1.0).abs() < f64::EPSILON {
                format!("{} {}{}", val, unit, z)
            } else {
                format!("{:.3} {}{}", val as f64 * scale, unit, z)
            }
        }
        "230" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let mfg = u16::from_be_bytes([payload[0], payload[1]]);
            let ident = u32::from_be_bytes([payload[2], payload[3], payload[4], payload[5]]);
            let ver = payload[6];
            let med = decode_dpt20_enum("114", payload[7]);
            format!("{:04X}:{:08} (v{}, {})", mfg, ident, ver, med)
        }
        "231" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let lang = sanitize_ascii_bytes(&payload[0..2]);
            let reg = sanitize_ascii_bytes(&payload[2..4]);
            format!("{}-{}", lang, reg)
        }
        "232" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            format!("RGB({}, {}, {})", payload[0], payload[1], payload[2])
        }
        "234" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            sanitize_ascii_bytes(&payload[0..2])
        }
        "235" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let energy = i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let tariff = payload[4];
            let validity = payload[5];
            // Inverted validity bits per 03_07_02 p. 94: 0 = valid, 1 = invalid
            let energy_invalid = (validity & 0x02) != 0;
            let tariff_invalid = (validity & 0x01) != 0;
            let e_str = if energy_invalid {
                "– Wh".to_string()
            } else {
                format!("{} Wh", energy)
            };
            let t_str = if tariff_invalid {
                "Tarif –".to_string()
            } else {
                format!("Tarif {}", tariff)
            };
            format!("{} ({})", e_str, t_str)
        }
        "236" => {
            if payload.is_empty() {
                return Some("–".to_string());
            }
            let b = payload[0];
            let deact = (b & 0x80) != 0;
            let prio = (b >> 4) & 0x07;
            let mode = b & 0x0F;
            format!("{}: Prio {}, Modus {}", if deact { "Deaktivieren" } else { "Aktivieren" }, prio, mode)
        }
        "237" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let raw = u16::from_be_bytes([payload[0], payload[1]]);
            let addr = raw & 0x3F;
            let is_group = (raw & 0x40) != 0;
            let is_read = (raw & 0x80) != 0;
            let flags = collect_bits_u32(raw as u32, &[
                (8, "Lampenfehler"),
                (9, "EVG-Fehler"),
                (10, "Konverterfehler"),
            ]);
            let addr_kind = if is_group { "Gruppe" } else { "Gerät" };
            if is_read {
                format!("Abfrage {} {}", addr_kind, addr)
            } else if flags.is_empty() {
                format!("{} {}: OK", addr_kind, addr)
            } else {
                format!("{} {}: {}", addr_kind, addr, flags.join(", "))
            }
        }
        "238" => {
            if payload.is_empty() {
                return Some("–".to_string());
            }
            let b = payload[0];
            if sub == "001" {
                let storage_dis = (b & 0x80) != 0;
                let inactive = (b & 0x40) != 0;
                let scn = (b & 0x3F) + 1;
                format!(
                    "Szene {} ({}, Speichern {})",
                    scn,
                    if inactive { "Inaktiv" } else { "Aktiv" },
                    if storage_dis { "Gesperrt" } else { "Erlaubt" }
                )
            } else {
                let addr = b & 0x3F;
                let flags = collect_bits_u32(b as u32, &[(6, "Lampenfehler"), (7, "EVG-Fehler")]);
                if flags.is_empty() {
                    format!("DALI {}: OK", addr)
                } else {
                    format!("DALI {}: {}", addr, flags.join(", "))
                }
            }
        }
        "239" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let pct = (payload[0] as f64 * 100.0 / 255.0).round() as u8;
            let active = (payload[1] & 0x01) != 0;
            format!("{} % ({})", pct, if active { "Aktiv" } else { "Inaktiv" })
        }
        "240" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let valid_h = (payload[2] & 0x01) != 0;
            let valid_s = (payload[2] & 0x02) != 0;
            let h = if valid_h {
                format!("{} %", (payload[0] as f64 * 100.0 / 255.0).round() as u8)
            } else {
                "–".to_string()
            };
            let s = if valid_s {
                format!("{} %", (payload[1] as f64 * 100.0 / 255.0).round() as u8)
            } else {
                "–".to_string()
            };
            format!("Behang {}, Lamelle {}", h, s)
        }
        "241" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let flags = u16::from_be_bytes([payload[2], payload[3]]);
            let valid_h = (flags & 0x4000) != 0;
            let valid_s = (flags & 0x8000) != 0;
            let h = if valid_h {
                format!("{} %", (payload[0] as f64 * 100.0 / 255.0).round() as u8)
            } else {
                "–".to_string()
            };
            let s = if valid_s {
                format!("{} %", (payload[1] as f64 * 100.0 / 255.0).round() as u8)
            } else {
                "–".to_string()
            };
            let attrs = collect_bits_u32(flags as u32, &[
                (0, "Oben"), (1, "Unten"), (2, "Schattenpos."), (3, "Ziel erreicht"),
                (4, "Behang-Limit"), (5, "Lamellen-Limit"), (6, "Wetteralarm"),
                (7, "Zwangsgeführt"), (8, "Gesperrt"), (9, "Handbedienung"), (10, "Fehler"),
            ]);
            if attrs.is_empty() {
                format!("Behang {}, Lamelle {}", h, s)
            } else {
                format!("Behang {}, Lamelle {} [{}]", h, s, attrs.join(", "))
            }
        }
        "242" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let x = u16::from_be_bytes([payload[0], payload[1]]) as f64 / 65535.0;
            let y = u16::from_be_bytes([payload[2], payload[3]]) as f64 / 65535.0;
            let pct = (payload[4] as f64 * 100.0 / 255.0).round() as u8;
            let c_valid = (payload[5] & 0x02) != 0;
            let b_valid = (payload[5] & 0x01) != 0;
            let xy_str = if c_valid { format!("x={:.4}, y={:.4}", x, y) } else { "xy=–".to_string() };
            let br_str = if b_valid { format!("Y={} %", pct) } else { "Y=–".to_string() };
            format!("xyY({}, {})", xy_str, br_str)
        }
        "243" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let time_ms = u16::from_be_bytes([payload[0], payload[1]]) as u32 * 100;
            let x = u16::from_be_bytes([payload[2], payload[3]]) as f64 / 65535.0;
            let y = u16::from_be_bytes([payload[4], payload[5]]) as f64 / 65535.0;
            let pct = (payload[6] as f64 * 100.0 / 255.0).round() as u8;
            let c_valid = (payload[7] & 0x02) != 0;
            let b_valid = (payload[7] & 0x01) != 0;
            let xy_str = if c_valid { format!("x={:.4}, y={:.4}", x, y) } else { "xy=–".to_string() };
            let br_str = if b_valid { format!("Y={} %", pct) } else { "Y=–".to_string() };
            format!("xyY({}, {}) ({:.1} s)", xy_str, br_str, time_ms as f64 / 1000.0)
        }
        "244" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let mode = match (payload[0] >> 4) & 0x0F {
                0 => "Unbekannt",
                1 => "Normalbetrieb",
                2 => "Sperrmodus",
                3 => "Hardware-Sperre",
                4 => "Ruhemodus",
                5 => "Notbetrieb",
                6 => "Erweiterter Notbetrieb",
                7 => "FT aktiv",
                8 => "DT aktiv",
                9 => "PDT aktiv",
                _ => "Reserviert",
            };
            let hs = payload[0] & 0x0F;
            let mut flags = Vec::new();
            if (hs & 0x01) != 0 { flags.push("HW-Sperre"); }
            if (hs & 0x02) != 0 { flags.push("HW-Schalter"); }
            if (payload[1] & 0x03) == 2 { flags.push("Fehler"); }
            if flags.is_empty() { mode.to_string() } else { format!("{} [{}]", mode, flags.join(", ")) }
        }
        "245" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let res_str = |n: u8| match n {
                1 => "OK",
                2 => "OK (verzögert)",
                3 => "Fehlgeschlagen",
                4 => "Fehlgeschlagen (verzögert)",
                5 => "Gestoppt",
                _ => "Unbekannt",
            };
            let ft = res_str((payload[0] >> 4) & 0x0F);
            let dt = res_str(payload[0] & 0x0F);
            let pdt = res_str((payload[1] >> 4) & 0x0F);
            format!("FT: {}, DT: {}, PDT: {}", ft, dt, pdt)
        }
        "246" => {
            if payload.len() < 2 {
                return Some(format_hex(payload));
            }
            let bs = payload[0];
            let bcl = payload[1];
            let level_str = if bcl == 255 {
                "Unbekannt".to_string()
            } else {
                format!("{} %", (bcl as f64 * 100.0 / 254.0).round() as u8)
            };
            let flags = collect_bits_u32(bs as u32, &[
                (0, "Fehler"),
                (1, "Dauerfehler"),
                (2, "Voll geladen"),
            ]);
            if flags.is_empty() {
                level_str
            } else {
                format!("{} [{}]", level_str, flags.join(", "))
            }
        }
        "247" => {
            if payload.len() < 12 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let tp1 = u16::from_be_bytes([payload[8], payload[9]]);
            let tp2 = u16::from_be_bytes([payload[10], payload[11]]);
            format!("{} (Intervall {} h, Dauer {} s)", dt, tp1, tp2)
        }
        "248" => {
            if payload.len() < 5 {
                return Some(format_hex(payload));
            }
            let valid_str = match payload[0] {
                0 => "Keine Info",
                1 => "Gültig",
                2 => "Ungültig",
                _ => "Unbekannt",
            };
            format!("{} (Min {}, Max {}, Nennzeit {} min)", valid_str, payload[1], payload[2], payload[3])
        }
        "249" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let time_100ms = u16::from_be_bytes([payload[0], payload[1]]);
            let kelvin = u16::from_be_bytes([payload[2], payload[3]]);
            let pct = (payload[4] as f64 * 100.0 / 255.0).round() as u8;
            let masks = payload[5];
            let b_str = if (masks & 0x01) != 0 { format!("{} %", pct) } else { "–".to_string() };
            let k_str = if (masks & 0x02) != 0 { format!("{} K", kelvin) } else { "–".to_string() };
            let t_str = if (masks & 0x04) != 0 { format!("{:.1} s", time_100ms as f64 * 0.1) } else { "–".to_string() };
            format!("{}, {} ({})", b_str, k_str, t_str)
        }
        "250" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            let masks = payload[2];
            let cct = if (masks & 0x02) != 0 { format_rel_step_control(payload[0]) } else { "–".to_string() };
            let cb = if (masks & 0x01) != 0 { format_rel_step_control(payload[1]) } else { "–".to_string() };
            format!("CCT: {}, Helligkeit: {}", cct, cb)
        }
        "251" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let masks = payload[5];
            let fmt_ch = |raw: u8, bit: u8| -> String {
                if (masks & (1 << bit)) != 0 {
                    format!("{} %", (raw as f64 * 100.0 / 255.0).round() as u8)
                } else {
                    "–".to_string()
                }
            };
            // payload[5]: bit 3 = mR, bit 2 = mG, bit 1 = mB, bit 0 = mW
            format!(
                "RGBW({}, {}, {}, {})",
                fmt_ch(payload[0], 3),
                fmt_ch(payload[1], 2),
                fmt_ch(payload[2], 1),
                fmt_ch(payload[3], 0)
            )
        }
        "252" => {
            if payload.len() < 5 {
                return Some(format_hex(payload));
            }
            // [R, G, B, W, Masks] per 03_07_02 p. 195
            let masks = payload[4];
            let fmt_ch = |raw: u8, bit: u8| -> String {
                if (masks & (1 << bit)) != 0 {
                    format_rel_step_control(raw)
                } else {
                    "–".to_string()
                }
            };
            format!(
                "R: {}, G: {}, B: {}, W: {}",
                fmt_ch(payload[0], 3),
                fmt_ch(payload[1], 2),
                fmt_ch(payload[2], 1),
                fmt_ch(payload[3], 0)
            )
        }
        "253" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let masks = payload[3];
            let s = if (masks & 0x04) != 0 { format_rel_step_control(payload[0]) } else { "–".to_string() };
            let c = if (masks & 0x02) != 0 { format_rel_step_control(payload[1]) } else { "–".to_string() };
            let b = if (masks & 0x01) != 0 { format_rel_step_control(payload[2]) } else { "–".to_string() };
            format!("S: {}, C: {}, B: {}", s, c, b)
        }
        "254" => {
            if payload.len() < 3 {
                return Some(format_hex(payload));
            }
            format!(
                "R: {}, G: {}, B: {}",
                format_rel_step_control(payload[0]),
                format_rel_step_control(payload[1]),
                format_rel_step_control(payload[2])
            )
        }
        "255" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let lon = f32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let lat = f32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
            if !lon.is_finite() || !lat.is_finite() {
                "Ungültig".to_string()
            } else {
                format!("{:.5}°, {:.5}°", lat, lon)
            }
        }
        "256" => {
            if payload.len() < 16 {
                return Some(format_hex(payload));
            }
            format!("{} → {}", decode_dpt19(&payload[0..8]), decode_dpt19(&payload[8..16]))
        }
        "257" => {
            if payload.len() < 12 {
                return Some(format_hex(payload));
            }
            let unit = exact_dpt_unit(norm);
            let fmt_f32 = |s: &[u8]| -> String {
                let v = f32::from_be_bytes([s[0], s[1], s[2], s[3]]);
                if !v.is_finite() {
                    "–".to_string()
                } else if unit.is_empty() {
                    format!("{:.2}", v)
                } else {
                    format!("{:.2} {}", v, unit)
                }
            };
            format!("L1 {} / L2 {} / L3 {}", fmt_f32(&payload[0..4]), fmt_f32(&payload[4..8]), fmt_f32(&payload[8..12]))
        }
        "265" => {
            if payload.len() < 9 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let b_label = format_dpt1_label(sub, payload[8] & 0x01);
            format!("{} | {}", dt, b_label)
        }
        "266" => {
            if payload.len() < 12 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let v = f32::from_be_bytes([payload[8], payload[9], payload[10], payload[11]]);
            let unit = exact_dpt_unit(norm);
            if !v.is_finite() {
                format!("{} | Ungültig", dt)
            } else {
                format!("{} | {:.2} {}", dt, v, unit)
            }
        }
        "267" => {
            if payload.len() < 9 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let txt = sanitize_utf8_bytes(&payload[8..]);
            format!("{} | {}", dt, txt)
        }
        "268" => {
            if payload.len() < 9 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let st = decode_dpt20_enum(sub, payload[8]);
            format!("{} | {}", dt, st)
        }
        "269" => {
            if payload.len() < 14 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let energy = decode_dpt2xx("235.001", "235", "001", &payload[8..14])?;
            format!("{} | {}", dt, energy)
        }
        "270" => {
            if payload.len() < 20 {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let norm_257 = format!("257.{}", sub);
            let phases = decode_dpt2xx(&norm_257, "257", sub, &payload[8..20])?;
            format!("{} | {}", dt, phases)
        }
        "271" => {
            if payload.len() < 7 {
                return Some(format_hex(payload));
            }
            let t = decode_dpt10(&payload[0..3]);
            let item = (payload[3] >> 4) & 0x0F;
            let total = payload[3] & 0x0F;
            let tariff = payload[4];
            let profile = (payload[5] >> 2) & 0x3F;
            let dry = payload[5] & 0x03;
            format!("{} | Profil {} ({}/{}) Tarif {}, Dry {}", t, profile, item, total, tariff, dry)
        }
        "272" => {
            if payload.len() < 7 {
                return Some(format_hex(payload));
            }
            let valid_str = match payload[0] {
                0 => "Keine Info",
                1 => "Gültig",
                2 => "Ungültig",
                _ => "Unbekannt",
            };
            let em_h = u16::from_be_bytes([payload[1], payload[2]]);
            let tot_h = u16::from_be_bytes([payload[3], payload[4]]);
            format!("{} (Not {} h, Gesamt {} h, Level {}, SA {})", valid_str, em_h, tot_h, payload[5], payload[6])
        }
        "273" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let mask = payload[0];
            let delay = u16::from_be_bytes([payload[1], payload[2]]);
            let prob = (payload[3] as f64 * 100.0 / 255.0).round() as u8;
            let max_v = crate::knxnet_ip::decode_knx_float2([payload[4], payload[5]]);
            let min_v = crate::knxnet_ip::decode_knx_float2([payload[6], payload[7]]);
            let unit = exact_dpt_unit(norm);
            let min_str = if (mask & 0x01) != 0 && !min_v.is_nan() { format!("{:.1} {}", min_v, unit) } else { "–".to_string() };
            let max_str = if (mask & 0x02) != 0 && !max_v.is_nan() { format!("{:.1} {}", max_v, unit) } else { "–".to_string() };
            let p_str = if (mask & 0x04) != 0 { format!("{} %", prob) } else { "–".to_string() };
            let d_str = if (mask & 0x08) != 0 { format!("in {} min", delay) } else { "–".to_string() };
            format!("{} .. {} ({}, {})", min_str, max_str, p_str, d_str)
        }
        "274" => {
            if payload.len() < 6 {
                return Some(format_hex(payload));
            }
            let mask = payload[0];
            let delay = u16::from_be_bytes([payload[1], payload[2]]);
            let prob = (payload[3] as f64 * 100.0 / 255.0).round() as u8;
            let max_deg = (payload[4] as f64 * 360.0 / 255.0).round() as u16;
            let min_deg = (payload[5] as f64 * 360.0 / 255.0).round() as u16;
            let min_str = if (mask & 0x01) != 0 { format!("{} °", min_deg) } else { "–".to_string() };
            let max_str = if (mask & 0x02) != 0 { format!("{} °", max_deg) } else { "–".to_string() };
            let p_str = if (mask & 0x04) != 0 { format!("{} %", prob) } else { "–".to_string() };
            let d_str = if (mask & 0x08) != 0 { format!("in {} min", delay) } else { "–".to_string() };
            format!("{} .. {} ({}, {})", min_str, max_str, p_str, d_str)
        }
        "275" => {
            if payload.len() < 8 {
                return Some(format_hex(payload));
            }
            let unit = if sub == "101" { "K" } else { "°C" };
            let fmt_f16 = |b0: u8, b1: u8| -> String {
                let v = crate::knxnet_ip::decode_knx_float2([b0, b1]);
                if v.is_nan() { "–".to_string() } else { format!("{:.1} {}", v, unit) }
            };
            format!(
                "Komfort {} / Standby {} / Eco {} / Schutz {}",
                fmt_f16(payload[0], payload[1]),
                fmt_f16(payload[2], payload[3]),
                fmt_f16(payload[4], payload[5]),
                fmt_f16(payload[6], payload[7])
            )
        }
        "276" => {
            if payload.len() < 4 {
                return Some(format_hex(payload));
            }
            let dc1 = (payload[0] as f64 * 100.0 / 255.0).round() as u8;
            let dc2 = (payload[1] as f64 * 100.0 / 255.0).round() as u8;
            let dc3 = (payload[2] as f64 * 100.0 / 255.0).round() as u8;
            let flags = collect_bits_u32(payload[3] as u32, &[
                (0, "TIC-Alarm"),
                (1, "Update"),
                (2, "DCA3"),
                (3, "DCA2"),
                (4, "DCA1"),
            ]);
            if flags.is_empty() {
                format!("F1 {} %, F2 {} %, F3 {} %", dc1, dc2, dc3)
            } else {
                format!("F1 {} %, F2 {} %, F3 {} % [{}]", dc1, dc2, dc3, flags.join(", "))
            }
        }
        "277" | "278" | "279" | "280" => {
            let count = match main {
                "277" => 4,
                "278" => 5,
                "279" => 6,
                _ => 11,
            };
            let needed = 12 + count * 6;
            if payload.len() < needed {
                return Some(format_hex(payload));
            }
            let label = sanitize_utf8_bytes(&payload[0..12]);
            let mut valid_regs = 0usize;
            for i in 0..count {
                let off = 12 + i * 6;
                if (payload[off + 5] & 0x02) == 0 {
                    valid_regs += 1;
                }
            }
            format!("{} ({}/{} Register gültig)", if label.is_empty() { "Register" } else { &label }, valid_regs, count)
        }
        "281" | "282" | "283" | "284" => {
            let count = match main {
                "281" => 4,
                "282" => 5,
                "283" => 6,
                _ => 11,
            };
            let needed = 8 + 12 + count * 6;
            if payload.len() < needed {
                return Some(format_hex(payload));
            }
            let dt = decode_dpt19(&payload[0..8]);
            let label = sanitize_utf8_bytes(&payload[8..20]);
            let mut valid_regs = 0usize;
            for i in 0..count {
                let off = 20 + i * 6;
                if (payload[off + 5] & 0x02) == 0 {
                    valid_regs += 1;
                }
            }
            format!(
                "{} | {} ({}/{} Register gültig)",
                dt,
                if label.is_empty() { "Register" } else { &label },
                valid_regs,
                count
            )
        }
        _ => return None,
    };
    Some(out)
}

/// Formats a raw KNX cEMI byte payload according to its DPT
pub fn format_dpt_value(dpt: &str, payload: &[u8]) -> (String, String) {
    let norm = normalize_dpt(dpt);
    let (main, sub) = norm.split_once('.').unwrap_or((norm.as_str(), "001"));

    if main == "1" {
        let val = payload.first().copied().unwrap_or(0) & 0x01;
        return (norm.clone(), format_dpt1_label(sub, val).to_string());
    }

    if payload.is_empty() {
        return (norm, "–".to_string());
    }

    match main {
        "2" => {
            let raw = payload[0] & 0x03;
            let control = (raw & 0x02) != 0;
            let val = raw & 0x01;
            let val_label = format_dpt1_label(sub, val);
            let text = if control {
                format!("Vorrang: {}", val_label)
            } else {
                format!("Kein Vorrang: {}", val_label)
            };
            (norm, text)
        }
        "3" => {
            let raw = payload[0] & 0x0F;
            let dir = (raw & 0x08) != 0;
            let step = raw & 0x07;
            let text = if step == 0 {
                "Stop (Break)".to_string()
            } else if sub == "008" {
                format!("{} (Schritt {})", if dir { "Ab" } else { "Auf" }, step)
            } else {
                format!("{} (Schritt {})", if dir { "Heller" } else { "Dunkler" }, step)
            };
            (norm, text)
        }
        "4" => {
            let b = payload[0];
            let text = if sub == "001" {
                if b > 0x7F {
                    format!("Ungültig (0x{:02X})", b)
                } else if (0x20..=0x7E).contains(&b) {
                    char::from(b).to_string()
                } else {
                    format!("CTRL (0x{:02X})", b)
                }
            } else if (0x20..=0x7E).contains(&b) || b >= 0xA0 {
                char::from(b).to_string()
            } else {
                format!("CTRL (0x{:02X})", b)
            };
            (norm, text)
        }
        "5" => {
            let raw = payload[0];
            let text = match sub {
                "001" => {
                    let pct = (raw as f64 * 100.0 / 255.0).round() as u8;
                    format!("{} %", pct)
                }
                "003" => {
                    let angle = (raw as f64 * 360.0 / 255.0).round() as u16;
                    format!("{} °", angle)
                }
                "006" if raw == 255 => "Reserviert (255)".to_string(),
                _ => {
                    let unit = exact_dpt_unit(&norm);
                    if unit.is_empty() {
                        format!("{}", raw)
                    } else {
                        format!("{} {}", raw, unit)
                    }
                }
            };
            (norm, text)
        }
        "6" => {
            if sub == "020" {
                let b = payload[0];
                // Bits 7..3: A..E with active-low polarity (0 = active, 1 = clear)
                let mut active = Vec::new();
                if (b & 0x80) == 0 { active.push("A"); }
                if (b & 0x40) == 0 { active.push("B"); }
                if (b & 0x20) == 0 { active.push("C"); }
                if (b & 0x10) == 0 { active.push("D"); }
                if (b & 0x08) == 0 { active.push("E"); }
                let mode_bits = b & 0x07;
                let mode_str = match mode_bits {
                    0b001 => "Modus 0".to_string(),
                    0b010 => "Modus 1".to_string(),
                    0b100 => "Modus 2".to_string(),
                    other => format!("Modus-Code {}", other),
                };
                let status_str = if active.is_empty() {
                    "-".to_string()
                } else {
                    active.join(", ")
                };
                return (norm, format!("{} (Status: {})", mode_str, status_str));
            }
            let val = payload[0] as i8;
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "7" => {
            if payload.len() < 2 {
                return (norm, format_hex(payload));
            }
            let val = u16::from_be_bytes([payload[0], payload[1]]);
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "8" => {
            if payload.len() < 2 {
                return (norm, format_hex(payload));
            }
            let val = i16::from_be_bytes([payload[0], payload[1]]);
            if sub == "010" {
                return (norm, format!("{:.2} %", val as f64 * 0.01));
            }
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "9" => {
            if payload.len() < 2 {
                return (norm, format_hex(payload));
            }
            let temp = crate::knxnet_ip::decode_knx_float2([payload[0], payload[1]]);
            if temp.is_nan() {
                return (norm, "Ungültig".to_string());
            }
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{:.1}", temp)
            } else {
                format!("{:.1} {}", temp, unit)
            };
            (norm, text)
        }
        "10" => {
            if payload.len() < 3 {
                return (norm, format_hex(payload));
            }
            (norm, decode_dpt10(payload))
        }
        "11" => {
            if payload.len() < 3 {
                return (norm, format_hex(payload));
            }
            (norm, decode_dpt11(payload))
        }
        "12" => {
            if payload.len() < 4 {
                return (norm, format_hex(payload));
            }
            let val = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "13" => {
            if payload.len() < 4 {
                return (norm, format_hex(payload));
            }
            let val = i32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "14" => {
            if payload.len() < 4 {
                return (norm, format_hex(payload));
            }
            let val = f32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            if !val.is_finite() {
                return (norm, "Ungültig".to_string());
            }
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{:.2}", val)
            } else {
                format!("{:.2} {}", val, unit)
            };
            (norm, text)
        }
        "15" => {
            if payload.len() < 4 {
                return (norm, format_hex(payload));
            }
            let nibbles = [
                (payload[0] >> 4) & 0x0F,
                payload[0] & 0x0F,
                (payload[1] >> 4) & 0x0F,
                payload[1] & 0x0F,
                (payload[2] >> 4) & 0x0F,
                payload[2] & 0x0F,
            ];
            let code: String = nibbles.iter().map(|&d| format!("{:X}", d)).collect();
            let b3 = payload[3];
            let err = (b3 & 0x80) != 0;
            let perm = (b3 & 0x40) != 0;
            let dir = (b3 & 0x20) != 0;
            let enc = (b3 & 0x10) != 0;
            let idx = b3 & 0x0F;
            let perm_str = if perm { "Erlaubt" } else { "Abgelehnt" };
            let mut extra = String::new();
            if err { extra.push_str(", Fehler"); }
            if enc { extra.push_str(", Verschlüsselt"); }
            if dir { extra.push_str(", R→L"); }
            (norm, format!("{} ({}, Idx {}{})", code, perm_str, idx, extra))
        }
        "16" => {
            let slice = &payload[..payload.len().min(14)];
            let text = if sub == "000" {
                sanitize_ascii_bytes(slice)
            } else {
                sanitize_iso_8859_1_bytes(slice)
            };
            (norm, text)
        }
        "17" => {
            let scn = (payload[0] & 0x3F) + 1;
            (norm, format!("Szene {}", scn))
        }
        "18" => {
            let byte = payload[0];
            let learn = (byte & 0x80) != 0;
            let scn = (byte & 0x3F) + 1;
            (norm, format!("Szene {} ({})", scn, if learn { "Lernen" } else { "Abrufen" }))
        }
        "19" => {
            if payload.len() < 8 {
                return (norm, format_hex(payload));
            }
            (norm, decode_dpt19(payload))
        }
        "20" => {
            let text = decode_dpt20_enum(sub, payload[0]);
            (norm, text)
        }
        "21" => {
            let text = decode_dpt21(sub, payload[0]);
            (norm, text)
        }
        "22" => {
            if payload.len() < 2 {
                return (norm, format_hex(payload));
            }
            let val = u16::from_be_bytes([payload[0], payload[1]]);
            let text = decode_dpt22(sub, val);
            (norm, text)
        }
        "23" => {
            let val = payload[0] & 0x03;
            let text = match sub {
                "001" => match val {
                    0 => "Aus",
                    1 => "Ein",
                    2 => "Aus/Ein",
                    _ => "Ein/Aus",
                },
                "002" => match val {
                    0 => "Kein Alarm",
                    1 => "Alarm Auf",
                    2 => "Alarm Ab",
                    _ => "Unbekannt",
                },
                "003" => match val {
                    0 => "Auf",
                    1 => "Ab",
                    2 => "Auf/Ab",
                    _ => "Ab/Auf",
                },
                "102" => match val {
                    0 => "Komfort/Economy",
                    1 => "Komfort/Keine",
                    2 => "Economy/Keine",
                    _ => "Schutz/Auto",
                },
                _ => return (norm, format!("Wert {}", val)),
            };
            (norm, text.to_string())
        }
        "24" => (norm, sanitize_iso_8859_1_bytes(payload)),
        "25" => {
            let busy = (payload[0] >> 4) & 0x0F;
            let nak = payload[0] & 0x0F;
            (norm, format!("Busy: {}, NAK: {}", busy, nak))
        }
        "26" => {
            let inactive = (payload[0] & 0x40) != 0;
            let scn = (payload[0] & 0x3F) + 1;
            (norm, format!("Szene {} ({})", scn, if inactive { "Inaktiv" } else { "Aktiv" }))
        }
        "27" => {
            if payload.len() < 4 {
                return (norm, format_hex(payload));
            }
            let mask = u16::from_be_bytes([payload[0], payload[1]]);
            let state = u16::from_be_bytes([payload[2], payload[3]]);
            if mask == 0 {
                return (norm, "Keine gültigen Ausgänge".to_string());
            }
            let parts: Vec<String> = (0..16)
                .filter(|&i| (mask >> i) & 1 == 1)
                .map(|i| format!("A{}:{}", i + 1, if (state >> i) & 1 == 1 { "EIN" } else { "AUS" }))
                .collect();
            (norm, parts.join(", "))
        }
        "28" => (norm, sanitize_utf8_bytes(payload)),
        "29" => {
            if payload.len() < 8 {
                return (norm, format_hex(payload));
            }
            let val = i64::from_be_bytes([
                payload[0], payload[1], payload[2], payload[3],
                payload[4], payload[5], payload[6], payload[7],
            ]);
            let unit = exact_dpt_unit(&norm);
            let text = if unit.is_empty() {
                format!("{}", val)
            } else {
                format!("{} {}", val, unit)
            };
            (norm, text)
        }
        "30" => {
            if payload.len() < 3 {
                return (norm, format_hex(payload));
            }
            let mask = ((payload[0] as u32) << 16) | ((payload[1] as u32) << 8) | (payload[2] as u32);
            if mask == 0 {
                return (norm, "Keine (0x000000)".to_string());
            }
            let channels: Vec<String> = (0..24)
                .filter(|&i| (mask >> i) & 1 == 1)
                .map(|i| format!("K{}", i + 1))
                .collect();
            (norm, channels.join(", "))
        }
        "31" => {
            let val = payload[0] & 0x07;
            let text = match val {
                0 => "Komfort / Economy",
                1 => "Komfort / –",
                2 => "Economy / –",
                3 => "Gebäudeschutz / Auto",
                4 => "Gebäudeschutz / –",
                5 => "Auto / –",
                6 => "Standby / –",
                7 => "Komfort / Standby",
                _ => "Unbekannt",
            };
            (norm, text.to_string())
        }
        _ => {
            if let Some(decoded) = decode_dpt2xx(&norm, main, sub, payload) {
                (norm, decoded)
            } else {
                (norm, format_hex(payload))
            }
        }
    }
}

/// Formats a JSON value (bool, number, string) according to its DPT for telegrams/logs
pub fn format_dpt_json_value(dpt: &str, value: &serde_json::Value) -> String {
    let norm = normalize_dpt(dpt);
    if norm.starts_with("1.") {
        let is_on = parse_dpt1_bool(value).unwrap_or(false);
        let sub = norm.split_once('.').map(|(_, s)| s).unwrap_or("001");
        return format_dpt1_label(sub, if is_on { 1 } else { 0 }).to_string();
    } else if norm.starts_with("5.") {
        let n = value.as_f64().unwrap_or(0.0);
        if norm == "5.001" {
            format!("{} %", n.round() as i64)
        } else if norm == "5.003" {
            format!("{} °", n.round() as i64)
        } else {
            let unit = exact_dpt_unit(&norm);
            if unit.is_empty() || norm == "5.004" || norm == "5.010" {
                format!("{}", n.round() as i64)
            } else {
                format!("{} {}", n.round() as i64, unit)
            }
        }
    } else if norm.starts_with("6.")
        || norm.starts_with("7.")
        || norm.starts_with("8.")
        || norm.starts_with("12.")
        || norm.starts_with("13.")
        || norm.starts_with("29.")
    {
        let n = value.as_f64().unwrap_or(0.0);
        let unit = exact_dpt_unit(&norm);
        if unit.is_empty() {
            format!("{}", n.round() as i64)
        } else {
            format!("{} {}", n.round() as i64, unit)
        }
    } else if norm.starts_with("9.") || norm.starts_with("14.") {
        let n = value.as_f64().unwrap_or(0.0);
        if n.is_nan() {
            return "Ungültig".to_string();
        }
        let unit = exact_dpt_unit(&norm);
        if unit.is_empty() {
            format!("{:.1}", n)
        } else {
            format!("{:.1} {}", n, unit)
        }
    } else if norm.starts_with("17.") {
        let n = value.as_u64().unwrap_or(0).min(63);
        format!("Szene {} (DPT 17.001)", n + 1)
    } else if norm.starts_with("18.") {
        let n = value.as_u64().unwrap_or(1);
        format!("Szene {} (DPT 18.001)", n)
    } else {
        match value {
            serde_json::Value::String(s) => s.clone(),
            _ => value.to_string(),
        }
    }
}

/// Checks if two DPT strings are compatible (e.g. "1.001" and "1.002", or "5.001" and "5.004", or either is empty/generic)
/// Modeled after ETS LinkGroupAddressDatapointQuestion & MismatchingObjectSize
pub fn are_dpts_compatible(dpt_a: &str, dpt_b: &str) -> bool {
    let strip_prefix_ci = |s: &str| -> String {
        let t = s.trim();
        let u = t.to_ascii_uppercase();
        if u.starts_with("DPST-") || u.starts_with("DPST_") {
            t[5..].to_string()
        } else if u.starts_with("DPST") {
            t[4..].to_string()
        } else if u.starts_with("DPT-") || u.starts_with("DPT_") {
            t[4..].to_string()
        } else if u.starts_with("DPT") {
            t[3..].to_string()
        } else {
            t.to_string()
        }
    };

    let clean_a = strip_prefix_ci(dpt_a);
    let clean_b = strip_prefix_ci(dpt_b);

    if clean_a.is_empty() || clean_b.is_empty() || clean_a.eq_ignore_ascii_case("var") || clean_b.eq_ignore_ascii_case("var") {
        return true;
    }

    let main_a = clean_a.split(['.', '-', '_']).next().unwrap_or(&clean_a);
    let main_b = clean_b.split(['.', '-', '_']).next().unwrap_or(&clean_b);

    main_a == main_b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dpt_lookup_seconds() {
        let meta = lookup_dpt("7.005").expect("Must find 7.005");
        assert_eq!(meta.name, "DPT_TimePeriodSec");
        assert_eq!(meta.unit, "s");
        assert!(!meta.is_float);
        assert_eq!(meta.step, Some(1.0));
        assert_eq!(meta.min, Some(0.0));
        assert_eq!(meta.max, Some(65535.0));
    }

    #[test]
    fn test_dpt_lookup_temperature() {
        let meta = lookup_dpt("9.001").expect("Must find 9.001");
        assert_eq!(meta.name, "DPT_Value_Temp");
        assert_eq!(meta.unit, "°C");
        assert!(meta.is_float);
    }

    #[test]
    fn test_format_dpt_value_seconds() {
        // 28 seconds (0x001C)
        let (dpt, formatted) = format_dpt_value("7.005", &[0x00, 0x1C]);
        assert_eq!(dpt, "7.005");
        assert_eq!(formatted, "28 s");
    }

    #[test]
    fn test_format_dpt_value_temperature() {
        let raw = crate::knxnet_ip::encode_knx_float2(21.5);
        let (dpt, formatted) = format_dpt_value("9.001", &raw);
        assert_eq!(dpt, "9.001");
        assert_eq!(formatted, "21.5 °C");
    }

    #[test]
    fn test_are_dpts_compatible() {
        assert!(are_dpts_compatible("1.001", "1.002"));
        assert!(are_dpts_compatible("DPST-1-1", "1.001"));
        assert!(are_dpts_compatible("5.001", "5.004"));
        assert!(are_dpts_compatible("", "1.001"));
        assert!(!are_dpts_compatible("1.001", "9.001"));
        assert!(!are_dpts_compatible("1.001", "5.001"));
    }

    #[test]
    fn test_normalize_dpt_short_and_idrefs() {
        assert_eq!(normalize_dpt("7.5"), "7.005");
        assert_eq!(normalize_dpt("9.1"), "9.001");
        assert_eq!(normalize_dpt("DPST-1-5 DPST-1-6"), "1.005");
        assert_eq!(normalize_dpt("  DPST-7-5   DPT-1  "), "7.005");
        assert_eq!(normalize_dpt("dpst-9-4"), "9.004");
        assert_eq!(normalize_dpt("DPT-9"), "9.001");
        assert_eq!(normalize_dpt("DPT-9.004"), "9.004");
        assert_eq!(normalize_dpt("232.600"), "232.600");
        assert_eq!(normalize_dpt(""), "1.001");
    }

    #[test]
    fn test_format_dpt_value_extended_types_and_invalid_dpt9() {
        // DPT 3.007 / 3.008
        assert_eq!(format_dpt_value("3.007", &[0x09]), ("3.007".to_string(), "Heller (Schritt 1)".to_string()));
        assert_eq!(format_dpt_value("3.007", &[0x03]), ("3.007".to_string(), "Dunkler (Schritt 3)".to_string()));
        assert_eq!(format_dpt_value("3.007", &[0x00]), ("3.007".to_string(), "Stop (Break)".to_string()));
        assert_eq!(format_dpt_value("3.008", &[0x0A]), ("3.008".to_string(), "Ab (Schritt 2)".to_string()));
        assert_eq!(format_dpt_value("3.008", &[0x02]), ("3.008".to_string(), "Auf (Schritt 2)".to_string()));

        // DPT 6.* (6.010 is now registered with unit "Impulse", 6.999 tests unitless unknown subtype)
        assert_eq!(format_dpt_value("6.001", &[0xF6]), ("6.001".to_string(), "-10 %".to_string()));
        assert_eq!(format_dpt_value("6.010", &[0x7F]), ("6.010".to_string(), "127 Impulse".to_string()));
        assert_eq!(format_dpt_value("6.999", &[0x7F]), ("6.999".to_string(), "127".to_string()));

        // DPT 9.* invalid 0x7FFF, registered 9.024 kW, & unknown subtype 9.999 unitless fallback
        assert_eq!(format_dpt_value("9.001", &[0x7F, 0xFF]), ("9.001".to_string(), "Ungültig".to_string()));
        assert_eq!(format_dpt_value("9.024", &[0x7F, 0xFF]), ("9.024".to_string(), "Ungültig".to_string()));
        let raw_21_5 = crate::knxnet_ip::encode_knx_float2(21.5);
        assert_eq!(format_dpt_value("9.024", &raw_21_5), ("9.024".to_string(), "21.5 kW".to_string()));
        assert_eq!(format_dpt_value("9.999", &raw_21_5), ("9.999".to_string(), "21.5".to_string()));

        // DPT 12.* and 13.*
        assert_eq!(format_dpt_value("12.001", &1000u32.to_be_bytes()), ("12.001".to_string(), "1000 Impulse".to_string()));
        assert_eq!(format_dpt_value("13.010", &(-42i32).to_be_bytes()), ("13.010".to_string(), "-42 Wh".to_string()));
        assert_eq!(format_dpt_value("13.999", &(-42i32).to_be_bytes()), ("13.999".to_string(), "-42".to_string()));

        // DPT 17.001
        assert_eq!(format_dpt_value("17.001", &[0x00]), ("17.001".to_string(), "Szene 1".to_string()));
        assert_eq!(format_dpt_value("17.001", &[0x3F]), ("17.001".to_string(), "Szene 64".to_string()));

        // DPT 232.600
        assert_eq!(format_dpt_value("232.600", &[255, 128, 0]), ("232.600".to_string(), "RGB(255, 128, 0)".to_string()));
    }

    #[test]
    fn test_format_dpt_json_value_bool_coercion() {
        for val in [
            serde_json::json!(true),
            serde_json::json!(1),
            serde_json::json!("1"),
            serde_json::json!("true"),
            serde_json::json!("on"),
            serde_json::json!("ein"),
            serde_json::json!("EIN"),
        ] {
            assert_eq!(format_dpt_json_value("1.001", &val), "EIN (1)");
        }
        for val in [
            serde_json::json!(false),
            serde_json::json!(0),
            serde_json::json!("0"),
            serde_json::json!("false"),
            serde_json::json!("off"),
            serde_json::json!("aus"),
        ] {
            assert_eq!(format_dpt_json_value("1.001", &val), "AUS (0)");
        }
    }

    #[test]
    fn test_standard_dpts_uniqueness_and_lookup_coverage() {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        for meta in STANDARD_DPTS {
            assert!(ids.insert(meta.id), "Duplicate DPT ID in STANDARD_DPTS: {}", meta.id);
        }
        assert!(STANDARD_DPTS.len() >= 450, "Expected >= 450 standard DPTs, got {}", STANDARD_DPTS.len());
        // Check lookup fallback for non-.001 families
        assert_eq!(lookup_dpt("15.999").map(|m| m.id), Some("15.000"));
        assert_eq!(lookup_dpt("29.999").map(|m| m.id), Some("29.010"));
        assert_eq!(lookup_dpt("232.999").map(|m| m.id), Some("232.600"));
        assert_eq!(lookup_dpt("251.999").map(|m| m.id), Some("251.600"));
        assert!(lookup_dpt("999.001").is_none());
    }

    #[test]
    fn test_dpt1_and_dpt2_subtypes() {
        assert_eq!(format_dpt_value("1.005", &[0x01]).1, "Alarm (1)");
        assert_eq!(format_dpt_value("1.019", &[0x00]).1, "Geschlossen (0)");
        assert_eq!(format_dpt_value("1.100", &[0x01]).1, "Heizen (1)");
        assert_eq!(format_dpt_value("1.1200", &[0x01]).1, "Erzeuger (1)");
        assert_eq!(format_dpt_value("1.1201", &[0x00]).1, "Positiv (0)");

        assert_eq!(format_dpt_value("2.001", &[0x03]).1, "Vorrang: EIN (1)");
        assert_eq!(format_dpt_value("2.001", &[0x02]).1, "Vorrang: AUS (0)");
        assert_eq!(format_dpt_value("2.001", &[0x00]).1, "Kein Vorrang: AUS (0)");
        assert_eq!(format_dpt_value("2.008", &[0x03]).1, "Vorrang: Ab (1)");
    }

    #[test]
    fn test_dpt4_5_6_8_10_11_14_15_16_19() {
        // 4.001 / 4.002
        assert_eq!(format_dpt_value("4.001", &[b'A']).1, "A");
        assert_eq!(format_dpt_value("4.001", &[0x0A]).1, "CTRL (0x0A)");
        assert_eq!(format_dpt_value("4.001", &[0xE4]).1, "Ungültig (0xE4)");
        assert_eq!(format_dpt_value("4.002", &[0xE4]).1, "ä");

        // 5.004 / 5.006 / 5.010 / 5.100
        assert_eq!(format_dpt_value("5.004", &[200]).1, "200 %");
        assert_eq!(format_dpt_value("5.006", &[3]).1, "3");
        assert_eq!(format_dpt_value("5.006", &[255]).1, "Reserviert (255)");
        assert_eq!(format_dpt_value("5.010", &[42]).1, "42 Impulse");
        assert_eq!(format_dpt_value("5.100", &[2]).1, "2 Stufe");

        // 6.020 active-low status bits A..E
        assert_eq!(format_dpt_value("6.020", &[0b0101_1001]).1, "Modus 0 (Status: A, C)");
        assert_eq!(format_dpt_value("6.020", &[0b1111_1010]).1, "Modus 1 (Status: -)");

        // 8.010
        assert_eq!(format_dpt_value("8.010", &(-1234i16).to_be_bytes()).1, "-12.34 %");

        // 10.001 TimeOfDay
        assert_eq!(format_dpt_value("10.001", &[0x2E, 0x1E, 0x05]).1, "Mo 14:30:05");
        assert_eq!(format_dpt_value("10.001", &[0x08, 0x05, 0x09]).1, "08:05:09");
        assert_eq!(format_dpt_value("10.001", &[0x18, 0x00, 0x00]).1, "Ungültig"); // hour 24 invalid in 10.001

        // 11.001 Date
        assert_eq!(format_dpt_value("11.001", &[0x07, 0x0C, 0x1A]).1, "07.12.2026");
        assert_eq!(format_dpt_value("11.001", &[0x1F, 0x01, 0x63]).1, "31.01.1999");
        assert_eq!(format_dpt_value("11.001", &[0x00, 0x0C, 0x1A]).1, "Ungültig");

        // 14.* NaN & finite
        assert_eq!(format_dpt_value("14.056", &1234.5f32.to_be_bytes()).1, "1234.50 W");
        assert_eq!(format_dpt_value("14.056", &f32::NAN.to_be_bytes()).1, "Ungültig");

        // 15.000 Access Data
        assert_eq!(format_dpt_value("15.000", &[0x12, 0x34, 0x56, 0x4D]).1, "123456 (Erlaubt, Idx 13)");
        assert_eq!(format_dpt_value("15.000", &[0x00, 0x00, 0x01, 0xB2]).1, "000001 (Abgelehnt, Idx 2, Fehler, Verschlüsselt, R→L)");

        // 16.000 & 16.001 strings (including ISO-8859-1 umlauts & control stripping)
        assert_eq!(format_dpt_value("16.000", b"Hallo\0Welt\0\0\0\0").1, "Hallo");
        assert_eq!(format_dpt_value("16.000", &[0x41, 0x07, 0xE4, 0x42]).1, "A?B");
        assert_eq!(format_dpt_value("16.001", &[0xE4, 0xF6, 0xFC, 0xDF, 0x00]).1, "äöüß");
        assert_eq!(format_dpt_value("16.001", &[0x00, 0x41]).1, "");

        // 19.001 DateTime (exact required vector + flags)
        assert_eq!(
            format_dpt_value("19.001", &[0x7E, 0x0C, 0x07, 0x30, 0x0C, 0x1B, 0x40, 0x00]),
            ("19.001".to_string(), "Mo 07.12.2026 16:12:27".to_string())
        );
        assert_eq!(
            format_dpt_value("19.001", &[0x7E, 0x0C, 0x07, 0x30, 0x0C, 0x1B, 0x80, 0x00]).1,
            "Mo 07.12.2026 16:12:27 [Fehler]"
        );
        assert_eq!(
            format_dpt_value("19.001", &[0x7E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0A, 0x00]).1,
            "Ungültig"
        );
    }

    #[test]
    fn test_dpt20_to_31_families() {
        // 20.*
        assert_eq!(format_dpt_value("20.102", &[1]).1, "Komfort");
        assert_eq!(format_dpt_value("20.102", &[99]).1, "Unbekannt");
        assert_eq!(format_dpt_value("20.105", &[3]).1, "Kühlen");
        assert_eq!(format_dpt_value("20.1004", &[5]).1, "KNX IP");
        assert_eq!(format_dpt_value("20.999", &[7]).1, "Wert 7");

        // 21.* (incl. 21.1010 LSB-first channels)
        assert_eq!(format_dpt_value("21.001", &[0x00]).1, "OK (0x00)");
        assert_eq!(format_dpt_value("21.001", &[0x0A]).1, "Fehler, Alarm");
        assert_eq!(format_dpt_value("21.1002", &[0x01]).1, "Sicherheitsfehler");
        assert_eq!(format_dpt_value("21.1010", &[0b0000_0101]).1, "Kanal 1, Kanal 3");
        assert_eq!(format_dpt_value("21.1201", &[0x05]).1, "Phase 1, Phase 3");

        // 22.* (incl. 22.1010 LSB-first channels & 22.1000 media)
        assert_eq!(format_dpt_value("22.1000", &0x0022u16.to_be_bytes()).1, "TP1, KNX IP");
        assert_eq!(format_dpt_value("22.1010", &0x8001u16.to_be_bytes()).1, "Kanal 1, Kanal 16");
        assert_eq!(format_dpt_value("22.1010", &[0x00, 0x00]).1, "Keine (0x0000)");

        // 23.*, 24.001, 25.1000, 26.001, 27.001, 28.001, 29.*, 30.1010, 31.101
        assert_eq!(format_dpt_value("23.001", &[2]).1, "Aus/Ein");
        assert_eq!(format_dpt_value("24.001", &[b'O', b'K', 0x00]).1, "OK");
        assert_eq!(format_dpt_value("25.1000", &[0x21]).1, "Busy: 2, NAK: 1");
        assert_eq!(format_dpt_value("26.001", &[0x44]).1, "Szene 5 (Inaktiv)");
        assert_eq!(format_dpt_value("27.001", &[0x00, 0x05, 0x00, 0x01]).1, "A1:EIN, A3:AUS");
        assert_eq!(format_dpt_value("27.001", &[0, 0, 0, 0]).1, "Keine gültigen Ausgänge");
        assert_eq!(format_dpt_value("28.001", "22,5 €\0".as_bytes()).1, "22,5 €");
        assert_eq!(format_dpt_value("29.010", &123_456_789_012i64.to_be_bytes()).1, "123456789012 Wh");
        assert_eq!(format_dpt_value("30.1010", &[0x80, 0x00, 0x05]).1, "K1, K3, K24");
        assert_eq!(format_dpt_value("31.101", &[0x07]).1, "Komfort / Standby");
    }

    #[test]
    fn test_dpt200_to_284_spec_vectors_and_short_payload_safety() {
        // 207.600 ValidActualValue bit 0
        assert_eq!(format_dpt_value("207.600", &[128, 0x01]).1, "50 %");
        assert_eq!(format_dpt_value("207.600", &[128, 0x80]).1, "– [Fehler]");

        // 235.001 inverted validity bits (0 = valid, 1 = invalid)
        let mut p235 = Vec::new();
        p235.extend_from_slice(&4200i32.to_be_bytes());
        p235.push(2);
        p235.push(0x00); // both valid
        assert_eq!(format_dpt_value("235.001", &p235).1, "4200 Wh (Tarif 2)");
        p235[5] = 0x02; // energy invalid, tariff valid
        assert_eq!(format_dpt_value("235.001", &p235).1, "– Wh (Tarif 2)");

        // 240.800 & 241.800 scaling 0..255 -> 0..100 %
        assert_eq!(format_dpt_value("240.800", &[255, 128, 0x03]).1, "Behang 100 %, Lamelle 50 %");
        assert_eq!(format_dpt_value("241.800", &[0, 255, 0xC0, 0x01]).1, "Behang 0 %, Lamelle 100 % [Oben]");

        // 242.600 & 251.600
        assert_eq!(format_dpt_value("242.600", &[0x80, 0x00, 0x40, 0x00, 255, 0x03]).1, "xyY(x=0.5000, y=0.2500, Y=100 %)");
        assert_eq!(format_dpt_value("251.600", &[255, 128, 0, 255, 0, 0x0B]).1, "RGBW(100 %, –, 0 %, 100 %)");
        assert_eq!(format_dpt_value("251.600", &[255, 128, 0, 255, 0, 0x0D]).1, "RGBW(100 %, 50 %, –, 100 %)");

        // 246.600 BCL == 255 -> Unbekannt
        assert_eq!(format_dpt_value("246.600", &[0x04, 254]).1, "100 % [Voll geladen]");
        assert_eq!(format_dpt_value("246.600", &[0x01, 255]).1, "Unbekannt [Fehler]");

        // 249.600 100ms time period + validity bits
        assert_eq!(format_dpt_value("249.600", &[0x00, 0x1E, 0x0F, 0xA0, 255, 0x07]).1, "100 %, 4000 K (3.0 s)");

        // 252.600 [R, G, B, W, Masks]
        assert_eq!(format_dpt_value("252.600", &[0x0B, 0x00, 0x02, 0x09, 0x0D]).1, "R: +3, G: Stop, B: –, W: +1");

        // 255.001 & 257.1200
        let mut p255 = Vec::new();
        p255.extend_from_slice(&13.405f32.to_be_bytes());
        p255.extend_from_slice(&52.52f32.to_be_bytes());
        assert_eq!(format_dpt_value("255.001", &p255).1, "52.52000°, 13.40500°");

        let mut p257 = Vec::new();
        p257.extend_from_slice(&1.5f32.to_be_bytes());
        p257.extend_from_slice(&2.5f32.to_be_bytes());
        p257.extend_from_slice(&3.5f32.to_be_bytes());
        assert_eq!(format_dpt_value("257.1200", &p257).1, "L1 1.50 A / L2 2.50 A / L3 3.50 A");

        // Short & empty payload safety (must never panic)
        for id in ["4.001", "7.001", "9.001", "10.001", "11.001", "14.056", "15.000", "16.001", "19.001", "22.1010", "24.001", "27.001", "28.001", "29.010", "30.1010", "232.600", "242.600", "251.600", "252.600", "277.1200", "284.1200"] {
            assert_eq!(format_dpt_value(id, &[]).1, "–", "empty payload for {}", id);
        }
        assert_eq!(format_dpt_value("19.001", &[0x7E, 0x0C]).1, "7E 0C");
        assert_eq!(format_dpt_value("251.600", &[0x01, 0x02, 0x03]).1, "01 02 03");
        assert_eq!(format_dpt_value("29.010", &[0xAA, 0xBB]).1, "AA BB");
    }
}
