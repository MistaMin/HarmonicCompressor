# Plugin QA: CLAP: Harmonic Compressor Test (OpenGrid)

| Check | Status | Detail |
|---|---|---|
| loads | PASS | CLAP: Harmonic Compressor Test (OpenGrid), 30 parameters |
| finite output | PASS | peak -4.8 dBFS |
| not silent | PASS | rms -18.1 dBFS |
| deterministic render | PASS | repeat differs by -240.0 dB |
| editor opens | PASS | 1120x813, 0.0% animates by itself |
| every parameter changes the sound | PASS |  |
| every parameter is shown in the GUI | PASS |  |
| state survives save and reopen | PASS |  |
| editor reopens | PASS | 5 close/open cycles |

| # | Parameter | Context | Audio | Visual |
|---|---|---|---|---|
| 0 | Algorithm |  | ok (-19.5 dB) | ok (22.189%) |
| 1 | Threshold |  | ok (-7.5 dB) | ok (31.615%) |
| 2 | Ratio |  | ok (-15.5 dB) | ok (21.449%) |
| 3 | Attack |  | ok (-11.9 dB) | ok (21.292%) |
| 4 | Release |  | ok (-19.1 dB) | ok (23.170%) |
| 5 | Knee |  | ok (-30.0 dB) | ok (22.055%) |
| 6 | Makeup Gain |  | ok (0.3 dB) | ok (24.432%) |
| 7 | Mix |  | ok (-11.8 dB) | ok (22.914%) |
| 8 | 2nd Harmonic |  | ok (-19.9 dB) | ok (22.791%) |
| 9 | 3rd Harmonic |  | ok (-13.1 dB) | ok (19.418%) |
| 10 | 4th Harmonic |  | ok (-25.0 dB) | ok (22.647%) |
| 11 | 5th Harmonic |  | ok (-19.7 dB) | ok (21.882%) |
| 12 | Sidechain Enable |  | ok (-15.1 dB) | ok (21.769%) |
| 13 | Sidechain Listen |  | ok (-11.8 dB) | ok (22.810%) |
| 14 | Sidechain HP Freq | Sidechain Enable=1, Threshold=0.2, Ratio=0.8 | ok (-12.6 dB) | ok (39.566%) |
| 15 | Auto Release |  | ok (-41.8 dB) | ok (21.905%) |
| 16 | Auto Attack |  | ok (-23.1 dB) | ok (21.901%) |
| 17 | Input Gain |  | ok (-0.1 dB) | ok (23.962%) |
| 18 | Output Gain |  | ok (0.3 dB) | ok (23.727%) |
| 19 | Oversample |  | ok (-6.7 dB) | ok (18.462%) |
| 20 | Oversample Filter |  | ok (-6.0 dB) | ok (22.043%) |
| 21 | Transient Enable |  | ok (-2.3 dB) | ok (23.393%) |
| 22 | Transient Attack | Transient Enable=1 | ok (-0.9 dB) | ok (17.506%) |
| 23 | Transient Sustain | Transient Enable=1 | ok (-25.7 dB) | ok (22.332%) |
| 24 | Transient Speed | Transient Enable=1, Transient Attack=1 | ok (-0.9 dB) | ok (17.943%) |
| 25 | Auto Gain |  | ok (-12.0 dB) | ok (23.356%) |
| 26 | Delta Monitor |  | ok (-3.3 dB) | ok (21.055%) |
| 27 | Bypass |  | ok (-6.1 dB) | ok (20.305%) |
| 28 | Wet |  | ok (-7.7 dB) | ok (21.862%) |
| 29 | Delta |  | ok (-3.5 dB) | ok (22.159%) |
