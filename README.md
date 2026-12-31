# FacturaFlow — D406-Viewer (Native Go GUI)

![Suport XML SAF-T ANAF](https://img.shields.io/badge/Suport%20XML%20SAF--T%20ANAF-16.02.2026%20(v4.1.16)-blue)
![Go](https://img.shields.io/badge/Go-1.27+-00ADD8?logo=go&logoColor=white)
![GUI](https://img.shields.io/badge/GUI-Nativ%20Fyne%20v2-success)

Aplicație desktop nativă scrisă în **Go (Fyne v2)** pentru inspectarea, auditarea și editarea puntuală a fișierelor XML **SAF-T D406 (România)**, fără browser și fără HTML.

---

> [!IMPORTANT]
> **Atenție — Scopul editării XML:**
> Modificarea directă a fișierului XML **nu reprezintă soluția completă** de corecție contabilă sau fiscală. Funcția de editare din D406-Viewer este destinată exclusiv **testării unor modificări mici, punctuale**, atunci când **DUKIntegrator** prezintă mai multe erori care nu par să aibă sens și aveți nevoie să izolați rapid cauza reală. Corecțiile definitive trebuie efectuate întotdeauna în aplicația sursă de contabilitate / ERP.

---

## Funcționalități

- **Suport complet de schemă XML SAF-T D406** (revizia ANAF **16.02.2026**, versiunea `4.1.16`), afișat permanent prin tag-ul `🏷️ XML SAF-T: 16.02.2026` în interfață și prin `--version`.
- **Navigare tip arbore (Sidebar Tree)** organizată pe structura oficială SAF-T:
  - **Prezentare**: Sumar & Audit, Antet Declarație (`Header`), Istoric Modificări (`Changelog` cu Undo individual și Undo All)
  - **MasterFiles**: Plan de Conturi, Clienți, Furnizori, Produse, Taxe & UM, Taxonomii, Tipuri Analiză & Mișcări, Stocuri Fizice, Proprietari, Active (Imobilizări)
  - **Contabilitate**: Registru Jurnal (Tranzacții), Linii Contabile
  - **Documente Sursă**: Facturi Vânzare, Facturi Achiziție, Plăți & Încasări, Mișcări de Bunuri (`MovementOfGoods`), Tranzacții Active (`AssetTransactions`)
  - **Referință ANAF**: Explorer complet cu căutare rapidă pentru nomenclatoarele oficiale (coduri TVA, WHT, impozite, tipuri facturi EN16931, mecanisme/metode de plată, UM, NC8 2026, Catalog Active, mișcări stocuri/active, cele 10 planuri de conturi, țări, județe, valute, IBAN).
- **Motor de Audit automat**:
  - Verificări de echilibru contabil (Registru Jurnal, Balanță de verificare, note neechilibrate, conturi duplicate sau lipsă).
  - Validare față de codurile oficiale ANAF (Antet, coduri TVA active/inactive, Tipuri Facturi, UM, NC8).
- **Salvare XML lossless & atomică**: păstrează namespace-urile (`nsSAFT:`), atributele și ordinea XSD a elementelor.
- **Export CSV** (UTF-8 cu BOM pentru Excel) pe toate tabelele principale.
- **Temă Light / Dark**.

---

## Moduri de utilizare

### 1. Mod interactiv (implicit)
Permite selectarea și schimbarea fișierului XML (prin dialog nativ sau drag & drop), editarea și salvarea în fișierul curent sau prin „Salvează ca...”.

```bash
./D406-Viewer
# sau cu pre-încărcarea unui fișier:
./D406-Viewer /cale/catre/D406_12345678_2026-11-30.xml
```

### 2. Mod integrat (`--no-interactive`)
Destinat apelării din alte aplicații (ex. `FacturaFlow-Accounting`):
- **Nu permite schimbarea fișierului** (ascunde butoanele de încărcare/salvare ca și dezactivează drag & drop).
- **Permite editarea completă** a fișierului primit și salvarea modificărilor direct pe disc.

```bash
./D406-Viewer --no-interactive /cale/catre/D406.xml

# Opțional, cu fișier de ieșire separat:
./D406-Viewer --no-interactive --file /cale/input.xml --output /cale/output.xml
```

### Opțiuni CLI

| Flag | Descriere |
| --- | --- |
| `--no-interactive` | Mod integrat: blochează schimbarea fișierului, dar permite editarea și salvarea lui. Necesită un fișier XML. |
| `--file <cale>` | Calea către fișierul XML SAF-T D406 de deschis (poate fi transmisă și ca argument pozițional). |
| `--output <cale>` | Cale opțională de salvare pentru XML-ul editat (implicit suprascrie fișierul deschis). |
| `--readonly` | Pornește aplicația cu editarea dezactivată inițial. |
| `--version` | Afișează versiunea aplicației și data suportului de schemă XML SAF-T. |

---

## Build local

Cerințe:
- **Go 1.24+** cu `CGO_ENABLED=1`
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux**: `libgl1-mesa-dev xorg-dev libxkbcommon-dev libwayland-dev pkg-config`
- **Windows**: MinGW-w64 (GCC)

```bash
cd Tools/D406-Viewer
go test ./internal/...
go build -o D406-Viewer .
```

---

## Actualizarea datelor din schema ANAF (opțional)

> Acest repository **nu include** fișiere provenite din surse terțe (precum fișierul Excel oficial `RO_SAFT_SchemaDefCod_*.xlsx` publicat de ANAF).

Dacă ANAF publică o versiune nouă a fișierului `RO_SAFT_SchemaDefCod_*.xlsx`, îl puteți descărca direct de pe portalul oficial ANAF și regenera fișierele interne comprimate cu scriptul inclus:

```bash
python3 scripts/extract_nomenclatures.py /cale/catre/RO_SAFT_SchemaDefCod_NOU.xlsx
```

---

## Release automat (GitHub Actions)

Workflow-ul [.github/workflows/release-d406-viewer.yml](.github/workflows/release-d406-viewer.yml) rulează testele, compilează binarele native pentru **macOS (arm64/amd64)**, **Linux (amd64)** și **Windows (amd64)** și publică automat un **GitHub Release** cu **Changelog generat din ultimele commit-uri** și fișier `SHA256SUMS.txt` la fiecare tag `v*` sau `d406-viewer-v*`.

---

## Licență și Termeni și Condiții

- **Licență ([LICENSE](LICENSE))**: Utilizarea programului este permisă gratuit **inclusiv într-un spațiu comercial** (uz intern pentru firme, cabinete de contabilitate etc.), însă **vânzarea, revânzarea sau comercializarea programului este strict interzisă** fără acordul scris al autorului.
- **Termeni și Condiții ([TERMS.md](TERMS.md))**: Dezvoltatorul software-ului **nu își asumă absolut niciun fel de răspundere** pentru fișierele XML editate de program. Programul trebuie utilizat **exclusiv în scopuri de testare și soluționare a problemelor** apărute la validarea și transmiterea declarației D406 — **o declarație modificată de acest program nu este o soluție completă și nici recomandată**.
