/*!
SAE J2012 diagnostic trouble code description catalog.

DTC descriptions are standardized by SAE J2012-DA, so they are pure data
requiring no vehicle access. The catalog covers the commonly encountered
codes across powertrain, chassis, body, and network systems; codes outside
the catalog fall back to a generic description.
*/

/// Returns the SAE J2012 description for `code`, or `None` when unknown.
pub fn description(code: &str) -> Option<&'static str> {
    match code {
        // P0000-P0099: fuel and air metering
        "P0001" => Some("Fuel Volume Regulator Control Circuit/Open"),
        "P0002" => Some("Fuel Volume Regulator Control Circuit Range/Performance"),
        "P0003" => Some("Fuel Volume Regulator Control Circuit Low"),
        "P0008" => Some("Engine Position System Performance (Bank 1)"),
        "P0010" => Some("A Camshaft Position Actuator Circuit (Bank 1)"),
        "P0011" => Some("Camshaft Position A - Timing Over-Advanced (Bank 1)"),
        "P0012" => Some("Camshaft Position A - Timing Over-Retarded (Bank 1)"),
        "P0013" => Some("B Camshaft Position Actuator Circuit (Bank 1)"),
        "P0016" => Some("Crankshaft/Camshaft Position Correlation (Bank 1 Sensor A)"),
        "P0020" => Some("A Camshaft Position Actuator Circuit (Bank 2)"),
        "P0021" => Some("Camshaft Position A - Timing Over-Advanced (Bank 2)"),
        "P0030" => Some("HO2S Heater Control Circuit (Bank 1 Sensor 1)"),
        "P0031" => Some("HO2S Heater Control Circuit Low (Bank 1 Sensor 1)"),
        "P0032" => Some("HO2S Heater Control Circuit High (Bank 1 Sensor 1)"),
        "P0036" => Some("HO2S Heater Control Circuit (Bank 1 Sensor 2)"),
        "P0051" => Some("HO2S Heater Control Circuit Low (Bank 2 Sensor 1)"),
        "P0069" => Some("Manifold Absolute Pressure - Barometric Pressure Correlation"),
        "P0070" => Some("Ambient Air Temperature Sensor Circuit"),
        "P0087" => Some("Fuel Rail/System Pressure Too Low"),
        "P0089" => Some("Fuel Pressure Regulator Performance"),
        "P0090" => Some("Fuel Pressure Regulator Control Circuit/Open"),
        "P0096" => Some("Intake Air Temperature Sensor 2 Circuit Range/Performance"),
        "P0097" => Some("Intake Air Temperature Sensor 2 Circuit Low"),
        "P0098" => Some("Intake Air Temperature Sensor 2 Circuit High"),

        // P0100-P0199: fuel and air metering
        "P0100" => Some("Mass or Volume Air Flow Circuit"),
        "P0101" => Some("Mass or Volume Air Flow Circuit Range/Performance"),
        "P0102" => Some("Mass or Volume Air Flow Circuit Low Input"),
        "P0103" => Some("Mass or Volume Air Flow Circuit High Input"),
        "P0105" => Some("Manifold Absolute Pressure/Barometric Pressure Circuit"),
        "P0106" => Some("Manifold Absolute Pressure/Barometric Pressure Circuit Range/Performance"),
        "P0107" => Some("Manifold Absolute Pressure/Barometric Pressure Circuit Low Input"),
        "P0108" => Some("Manifold Absolute Pressure/Barometric Pressure Circuit High Input"),
        "P0110" => Some("Intake Air Temperature Sensor 1 Circuit"),
        "P0111" => Some("Intake Air Temperature Sensor 1 Circuit Range/Performance"),
        "P0112" => Some("Intake Air Temperature Sensor 1 Circuit Low Input"),
        "P0113" => Some("Intake Air Temperature Sensor 1 Circuit High Input"),
        "P0115" => Some("Engine Coolant Temperature Circuit"),
        "P0116" => Some("Engine Coolant Temperature Circuit Range/Performance"),
        "P0117" => Some("Engine Coolant Temperature Circuit Low Input"),
        "P0118" => Some("Engine Coolant Temperature Circuit High Input"),
        "P0119" => Some("Engine Coolant Temperature Circuit Intermittent"),
        "P0120" => Some("Throttle/Pedal Position Sensor A Circuit"),
        "P0121" => Some("Throttle/Pedal Position Sensor A Circuit Range/Performance"),
        "P0122" => Some("Throttle/Pedal Position Sensor A Circuit Low Input"),
        "P0123" => Some("Throttle/Pedal Position Sensor A Circuit High Input"),
        "P0125" => Some("Insufficient Coolant Temperature for Closed Loop Fuel Control"),
        "P0128" => {
            Some("Coolant Thermostat (Coolant Temperature Below Thermostat Regulating Temperature)")
        }
        "P0130" => Some("O2 Sensor Circuit (Bank 1 Sensor 1)"),
        "P0131" => Some("O2 Sensor Circuit Low Voltage (Bank 1 Sensor 1)"),
        "P0132" => Some("O2 Sensor Circuit High Voltage (Bank 1 Sensor 1)"),
        "P0133" => Some("O2 Sensor Circuit Slow Response (Bank 1 Sensor 1)"),
        "P0134" => Some("O2 Sensor Circuit No Activity Detected (Bank 1 Sensor 1)"),
        "P0135" => Some("O2 Sensor Heater Circuit (Bank 1 Sensor 1)"),
        "P0136" => Some("O2 Sensor Circuit (Bank 1 Sensor 2)"),
        "P0137" => Some("O2 Sensor Circuit Low Voltage (Bank 1 Sensor 2)"),
        "P0138" => Some("O2 Sensor Circuit High Voltage (Bank 1 Sensor 2)"),
        "P0140" => Some("O2 Sensor Circuit No Activity Detected (Bank 1 Sensor 2)"),
        "P0141" => Some("O2 Sensor Heater Circuit (Bank 1 Sensor 2)"),
        "P0150" => Some("O2 Sensor Circuit (Bank 2 Sensor 1)"),
        "P0151" => Some("O2 Sensor Circuit Low Voltage (Bank 2 Sensor 1)"),
        "P0152" => Some("O2 Sensor Circuit High Voltage (Bank 2 Sensor 1)"),
        "P0155" => Some("O2 Sensor Heater Circuit (Bank 2 Sensor 1)"),
        "P0156" => Some("O2 Sensor Circuit (Bank 2 Sensor 2)"),
        "P0171" => Some("System Too Lean (Bank 1)"),
        "P0172" => Some("System Too Rich (Bank 1)"),
        "P0174" => Some("System Too Lean (Bank 2)"),
        "P0175" => Some("System Too Rich (Bank 2)"),
        "P0180" => Some("Fuel Temperature Sensor A Circuit"),
        "P0190" => Some("Fuel Rail Pressure Sensor Circuit"),
        "P0191" => Some("Fuel Rail Pressure Sensor Circuit Range/Performance"),
        "P0192" => Some("Fuel Rail Pressure Sensor Circuit Low Input"),
        "P0193" => Some("Fuel Rail Pressure Sensor Circuit High Input"),

        // P0200-P0299: fuel and air metering (injectors)
        "P0201" => Some("Cylinder 1 Injector Circuit/Open"),
        "P0202" => Some("Cylinder 2 Injector Circuit/Open"),
        "P0203" => Some("Cylinder 3 Injector Circuit/Open"),
        "P0204" => Some("Cylinder 4 Injector Circuit/Open"),
        "P0205" => Some("Cylinder 5 Injector Circuit/Open"),
        "P0206" => Some("Cylinder 6 Injector Circuit/Open"),
        "P0217" => Some("Engine Overtemperature Condition"),
        "P0218" => Some("Transmission Overtemperature Condition"),
        "P0230" => Some("Fuel Pump Primary Circuit"),
        "P0231" => Some("Fuel Pump Secondary Circuit Low"),
        "P0232" => Some("Fuel Pump Secondary Circuit High"),
        "P0261" => Some("Cylinder 1 Injector Circuit Low"),
        "P0262" => Some("Cylinder 1 Injector Circuit High"),
        "P0264" => Some("Cylinder 2 Injector Circuit Low"),
        "P0265" => Some("Cylinder 2 Injector Circuit High"),
        "P0267" => Some("Cylinder 3 Injector Circuit Low"),
        "P0268" => Some("Cylinder 3 Injector Circuit High"),
        "P0270" => Some("Cylinder 4 Injector Circuit Low"),
        "P0271" => Some("Cylinder 4 Injector Circuit High"),
        "P0299" => Some("Turbocharger/Supercharger Underboost Condition"),

        // P0300-P0399: misfires
        "P0300" => Some("Random/Multiple Cylinder Misfire Detected"),
        "P0301" => Some("Cylinder 1 Misfire Detected"),
        "P0302" => Some("Cylinder 2 Misfire Detected"),
        "P0303" => Some("Cylinder 3 Misfire Detected"),
        "P0304" => Some("Cylinder 4 Misfire Detected"),
        "P0305" => Some("Cylinder 5 Misfire Detected"),
        "P0306" => Some("Cylinder 6 Misfire Detected"),
        "P0315" => Some("Crankshaft Position System Variation Not Learned"),
        "P0316" => Some("Engine Misfire Detected on Startup (First 1000 Revolutions)"),
        "P0327" => Some("Knock Sensor 1 Circuit Low (Bank 1)"),
        "P0330" => Some("Knock Sensor 2 Circuit (Bank 2)"),
        "P0335" => Some("Crankshaft Position Sensor A Circuit"),
        "P0336" => Some("Crankshaft Position Sensor A Circuit Range/Performance"),
        "P0340" => Some("Camshaft Position Sensor A Circuit (Bank 1)"),
        "P0341" => Some("Camshaft Position Sensor A Circuit Range/Performance (Bank 1)"),
        "P0345" => Some("Camshaft Position Sensor A Circuit (Bank 2)"),
        "P0351" => Some("Ignition Coil A Primary/Secondary Circuit"),
        "P0352" => Some("Ignition Coil B Primary/Secondary Circuit"),
        "P0353" => Some("Ignition Coil C Primary/Secondary Circuit"),
        "P0354" => Some("Ignition Coil D Primary/Secondary Circuit"),
        "P0365" => Some("Camshaft Position Sensor B Circuit (Bank 1)"),
        "P0370" => Some("Timing Reference High Resolution Signal A"),
        "P0385" => Some("Crankshaft Position Sensor B Circuit"),
        "P0390" => Some("B Camshaft Position Sensor Circuit (Bank 1)"),

        // P0400-P0499: auxiliary emissions controls
        "P0400" => Some("Exhaust Gas Recirculation Flow"),
        "P0401" => Some("Exhaust Gas Recirculation Flow Insufficient Detected"),
        "P0402" => Some("Exhaust Gas Recirculation Flow Excessive Detected"),
        "P0403" => Some("Exhaust Gas Recirculation Circuit"),
        "P0404" => Some("Exhaust Gas Recirculation Circuit Range/Performance"),
        "P0405" => Some("Exhaust Gas Recirculation Sensor A Circuit Low"),
        "P0406" => Some("Exhaust Gas Recirculation Sensor A Circuit High"),
        "P0420" => Some("Catalyst System Efficiency Below Threshold (Bank 1)"),
        "P0430" => Some("Catalyst System Efficiency Below Threshold (Bank 2)"),
        "P0440" => Some("Evaporative Emission Control System"),
        "P0441" => Some("Evaporative Emission Control System Incorrect Purge Flow"),
        "P0442" => Some("Evaporative Emission Control System Leak Detected (Small Leak)"),
        "P0443" => Some("Evaporative Emission Control System Purge Control Circuit"),
        "P0446" => Some("Evaporative Emission Control System Vent Control Circuit"),
        "P0450" => Some("Evaporative Emission Control System Pressure Sensor"),
        "P0451" => Some("Evaporative Emission Control System Pressure Sensor Range/Performance"),
        "P0452" => Some("Evaporative Emission Control System Pressure Sensor Low Input"),
        "P0453" => Some("Evaporative Emission Control System Pressure Sensor High Input"),
        "P0455" => Some("Evaporative Emission Control System Leak Detected (Large Leak)"),
        "P0456" => Some("Evaporative Emission Control System Leak Detected (Very Small Leak)"),
        "P0460" => Some("Fuel Level Sensor Circuit"),
        "P0461" => Some("Fuel Level Sensor Circuit Range/Performance"),
        "P0462" => Some("Fuel Level Sensor Circuit Low Input"),
        "P0463" => Some("Fuel Level Sensor Circuit High Input"),
        "P0480" => Some("Fan 1 Control Circuit"),
        "P0481" => Some("Fan 2 Control Circuit"),

        // P0500-P0599: vehicle speed and idle control
        "P0500" => Some("Vehicle Speed Sensor A"),
        "P0501" => Some("Vehicle Speed Sensor A Range/Performance"),
        "P0505" => Some("Idle Air Control System"),
        "P0506" => Some("Idle Air Control System RPM Lower Than Expected"),
        "P0507" => Some("Idle Air Control System RPM Higher Than Expected"),
        "P0520" => Some("Engine Oil Pressure Sensor/Switch Circuit"),
        "P0521" => Some("Engine Oil Pressure Sensor/Switch Circuit Range/Performance"),
        "P0522" => Some("Engine Oil Pressure Sensor/Switch Circuit Low Voltage"),
        "P0523" => Some("Engine Oil Pressure Sensor/Switch Circuit High Voltage"),
        "P0555" => Some("Brake Booster Pressure Sensor Circuit"),
        "P0560" => Some("System Voltage"),
        "P0561" => Some("System Voltage Unstable"),
        "P0562" => Some("System Voltage Low"),
        "P0563" => Some("System Voltage High"),
        "P0565" => Some("Cruise Control Signal Circuit"),
        "P0571" => Some("Brake Switch A Circuit"),
        "P0572" => Some("Brake Switch A Circuit Low"),
        "P0573" => Some("Brake Switch A Circuit High"),

        // P0600-P0699: computer output circuits
        "P0601" => Some("Internal Control Module Memory Check Sum Error"),
        "P0602" => Some("Control Module Programming Error"),
        "P0603" => Some("Internal Control Module Keep Alive Memory (KAM) Error"),
        "P0604" => Some("Internal Control Module Random Access Memory (RAM) Error"),
        "P0605" => Some("Internal Control Module Read Only Memory (ROM) Error"),
        "P0606" => Some("PCM Processor Internal Test Failure"),
        "P0607" => Some("Control Module Performance"),
        "P0615" => Some("Starter Relay Circuit"),
        "P0616" => Some("Starter Relay Circuit Low"),
        "P0617" => Some("Starter Relay Circuit High"),
        "P0620" => Some("Generator Control Circuit"),
        "P0621" => Some("Generator Lamp L Terminal Circuit"),
        "P0622" => Some("Generator Field Terminal Circuit"),
        "P0627" => Some("Fuel Pump A Control Circuit/Open"),
        "P0657" => Some("Actuator Supply Voltage A Circuit/Open"),

        // P0700-P0799: transmission
        "P0700" => Some("Transmission Control System (MIL Request)"),
        "P0705" => Some("Transmission Range Sensor Circuit (PRNDL Input)"),
        "P0706" => Some("Transmission Range Sensor Circuit Range/Performance"),
        "P0707" => Some("Transmission Range Sensor Circuit Low Input"),
        "P0708" => Some("Transmission Range Sensor Circuit High Input"),
        "P0710" => Some("Transmission Fluid Temperature Sensor A Circuit"),
        "P0711" => Some("Transmission Fluid Temperature Sensor A Circuit Range/Performance"),
        "P0712" => Some("Transmission Fluid Temperature Sensor A Circuit Low Input"),
        "P0713" => Some("Transmission Fluid Temperature Sensor A Circuit High Input"),
        "P0715" => Some("Input/Turbine Speed Sensor A Circuit"),
        "P0716" => Some("Input/Turbine Speed Sensor A Circuit Range/Performance"),
        "P0717" => Some("Input/Turbine Speed Sensor A Circuit No Signal"),
        "P0720" => Some("Output Speed Sensor Circuit"),
        "P0721" => Some("Output Speed Sensor Circuit Range/Performance"),
        "P0722" => Some("Output Speed Sensor Circuit No Signal"),
        "P0730" => Some("Incorrect Gear Ratio"),
        "P0731" => Some("Gear 1 Incorrect Ratio"),
        "P0732" => Some("Gear 2 Incorrect Ratio"),
        "P0733" => Some("Gear 3 Incorrect Ratio"),
        "P0734" => Some("Gear 4 Incorrect Ratio"),
        "P0735" => Some("Gear 5 Incorrect Ratio"),
        "P0736" => Some("Reverse Incorrect Ratio"),
        "P0740" => Some("Torque Converter Clutch Circuit/Open"),
        "P0741" => Some("Torque Converter Clutch Circuit Performance or Stuck Off"),
        "P0742" => Some("Torque Converter Clutch Circuit Stuck On"),
        "P0750" => Some("Shift Solenoid A"),
        "P0751" => Some("Shift Solenoid A Performance or Stuck Off"),
        "P0755" => Some("Shift Solenoid B"),
        "P0756" => Some("Shift Solenoid B Performance or Stuck Off"),
        "P0760" => Some("Shift Solenoid C"),
        "P0761" => Some("Shift Solenoid C Performance or Stuck Off"),
        "P0765" => Some("Shift Solenoid D"),
        "P0770" => Some("Shift Solenoid E"),
        "P0780" => Some("Shift Error"),

        // P1xxx: manufacturer-specific powertrain (Ford common)
        "P1000" => Some("OBD Monitor Readiness Not Completed"),
        "P1001" => Some("Key On Engine Running Self-Test Not Completed"),
        "P1116" => Some("Engine Coolant Temperature Sensor Out of Self Test Range"),
        "P1260" => Some("Theft Detected - Engine Disabled"),
        "P1285" => Some("Cylinder Head Overtemperature"),
        "P1299" => Some("Cylinder Head Overtemperature Protection Active"),
        "P1450" => Some("Unable to Bleed Up Fuel Tank Vacuum"),
        "P1464" => Some("A/C Demand Out of Self Test Range"),
        "P1633" => Some("Keep Alive Memory Power Loss"),
        "P1701" => Some("Reverse Engagement Switch Circuit Malfunction"),

        // Cxxx: chassis
        "C0035" => Some("Left Front Wheel Speed Sensor Circuit"),
        "C0036" => Some("Left Front Wheel Speed Sensor Circuit Range/Performance"),
        "C0040" => Some("Right Front Wheel Speed Sensor Circuit"),
        "C0041" => Some("Right Front Wheel Speed Sensor Circuit Range/Performance"),
        "C0045" => Some("Left Rear Wheel Speed Sensor Circuit"),
        "C0050" => Some("Right Rear Wheel Speed Sensor Circuit"),
        "C0051" => Some("Right Rear Wheel Speed Sensor Circuit Range/Performance"),
        "C0055" => Some("Steering Angle Sensor Circuit"),
        "C1095" => Some("ABS Pump Motor Circuit"),
        "C1233" => Some("Left Front Wheel Speed Sensor Signal Missing"),
        "C1234" => Some("Right Front Wheel Speed Sensor Signal Missing"),
        "C1955" => Some("Steering Angle Sensor Neutral Not Learned"),

        // Bxxx: body
        "B0001" => Some("Driver Frontal Stage 1 Deployment Control"),
        "B0012" => Some("Passenger Frontal Stage 1 Deployment Control"),
        "B0081" => Some("1st Row - Driver Seatbelt Load Sensor"),
        "B0092" => Some("Left Front Restraints Sensor"),
        "B10D0" => Some("Restraint System Malfunction"),
        "B1213" => Some("Fewer Than 3 Keys Programmed to the Vehicle"),
        "B1318" => Some("Battery Voltage Low"),
        "B1342" => Some("ECU is Damaged"),
        "B1601" => Some("PATS Transceiver Signal Invalid"),
        "B2477" => Some("Module Configuration Failure"),

        // Uxxx: network / communication
        "U0001" => Some("High Speed CAN Communication Bus"),
        "U0100" => Some("Lost Communication With ECM/PCM A"),
        "U0101" => Some("Lost Communication With TCM"),
        "U0102" => Some("Lost Communication With Transfer Case Control Module"),
        "U0103" => Some("Lost Communication With Gear Shift Module"),
        "U0104" => Some("Lost Communication With Cruise Control Module"),
        "U0105" => Some("Lost Communication With Fuel Injector Control Module"),
        "U0106" => Some("Lost Communication With Glow Plug Control Module"),
        "U0109" => Some("Lost Communication With Fuel Pump Control Module"),
        "U0114" => Some("Lost Communication With Four Wheel Drive Clutch Control Module"),
        "U0121" => Some("Lost Communication With ABS Control Module"),
        "U0129" => Some("Lost Communication With Electronic Stability Control Module"),
        "U0131" => Some("Lost Communication With Power Steering Control Module"),
        "U0140" => Some("Lost Communication With Body Control Module"),
        "U0141" => Some("Lost Communication With Body Control Module A"),
        "U0146" => Some("Lost Communication With Gateway A"),
        "U0151" => Some("Lost Communication With Restraints Control Module"),
        "U0155" => Some("Lost Communication With Instrument Panel Cluster (IPC) Control Module"),
        "U0159" => Some("Lost Communication With Information Center A"),
        "U0164" => Some("Lost Communication With HVAC Control Module"),
        "U0182" => Some("Lost Communication With Lighting Control Module A"),
        "U0184" => Some("Lost Communication With Radio"),
        "U0195" => Some("Lost Communication With Driver Seat Module A"),
        "U0197" => Some("Lost Communication With Telematic Control Module"),
        "U0202" => Some("Lost Communication With Driver Door Module A"),
        "U0211" => Some("Lost Communication With Passenger Door Module A"),
        "U0232" => Some("Lost Communication With Side Obstacle Detection Control Module Left"),
        "U0401" => Some("Invalid Data Received From ECM/PCM"),
        "U0422" => Some("Invalid Data Received From Body Control Module"),
        "U1000" => Some("Vehicle Communication Bus (CAN)"),
        "U1900" => Some("Vehicle Communication Bus (CAN) - Received Invalid Data"),
        "U2023" => Some("Fault Received From Vehicle Speed Signal"),
        "U2100" => Some("Initial Configuration Not Complete"),
        "U2101" => Some("Invalid/Missing Configuration - Powertrain Control Module"),

        _ => None,
    }
}

/// Returns the catalog description for `code`, or a generic description when unknown.
pub fn description_or_generic(code: &str) -> String {
    description(code)
        .map(str::to_string)
        .unwrap_or_else(|| format!("Diagnostic Trouble Code {code}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_codes_resolve() {
        assert_eq!(
            description("P0300"),
            Some("Random/Multiple Cylinder Misfire Detected")
        );
        assert_eq!(
            description("U0100"),
            Some("Lost Communication With ECM/PCM A")
        );
        assert_eq!(
            description("P0420"),
            Some("Catalyst System Efficiency Below Threshold (Bank 1)")
        );
    }

    #[test]
    fn unknown_codes_fall_back() {
        assert_eq!(description("P7999"), None);
        assert_eq!(
            description_or_generic("P7999"),
            "Diagnostic Trouble Code P7999"
        );
    }

    #[test]
    fn every_system_letter_is_represented() {
        for (letter, code) in [
            ("P", "P0300"),
            ("C", "C0035"),
            ("B", "B0001"),
            ("U", "U0100"),
        ] {
            assert!(
                description(code).is_some(),
                "system {letter} has no catalog entries"
            );
        }
    }
}
