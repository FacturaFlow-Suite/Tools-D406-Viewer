#!/usr/bin/env python3
"""
Extracts all ANAF SAF-T D406 nomenclatures from RO_SAFT_SchemaDefCod_*.xlsx
into gzipped JSON files embedded by the Go D406-Viewer binary.
"""
import gzip
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
import zipfile

NS = {
    "m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
}


def load_xlsx(path):
    z = zipfile.ZipFile(path, "r")
    ss = []
    if "xl/sharedStrings.xml" in z.namelist():
        root = ET.fromstring(z.read("xl/sharedStrings.xml"))
        for si in root.findall("m:si", NS):
            ss.append(
                "".join(
                    t.text or ""
                    for t in si.iter("{http://schemas.openxmlformats.org/spreadsheetml/2006/main}t")
                )
            )
    wb = ET.fromstring(z.read("xl/workbook.xml"))
    rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
    rel_map = {rel.attrib["Id"]: rel.attrib["Target"] for rel in rels}
    sheet_map = {}
    for s in wb.findall(".//m:sheet", NS):
        name = s.attrib["name"]
        target = rel_map[s.attrib["{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"]]
        if not target.startswith("xl/"):
            target = "xl/" + target.lstrip("/")
        sheet_map[name] = target
    return z, ss, sheet_map


def clean(val):
    if not val:
        return ""
    return re.sub(r"\s+", " ", val.replace("\xa0", " ")).strip()


def read_sheet_rows(z, ss, target):
    sroot = ET.fromstring(z.read(target))
    rows = []
    for r in sroot.findall(".//m:sheetData/m:row", NS):
        rn = int(r.attrib.get("r", "0"))
        vals = {}
        for c in r.findall("m:c", NS):
            ref = c.attrib.get("r", "")
            m = re.match(r"([A-Z]+)", ref)
            if not m:
                continue
            col = m.group(1)
            t = c.attrib.get("t", "")
            v_el = c.find("m:v", NS)
            is_el = c.find("m:is", NS)
            val = ""
            if t == "s" and v_el is not None and v_el.text is not None:
                val = ss[int(v_el.text)]
            elif t == "inlineStr" and is_el is not None:
                val = "".join(
                    x.text or ""
                    for x in is_el.iter("{http://schemas.openxmlformats.org/spreadsheetml/2006/main}t")
                )
            elif v_el is not None and v_el.text is not None:
                val = v_el.text
            val = clean(val)
            if val:
                vals[col] = val
        if vals:
            rows.append((rn, vals))
    return rows


def extract_vat_sheet(z, ss, sm, sheet_name, category):
    items = []
    if sheet_name not in sm:
        return items
    rows = read_sheet_rows(z, ss, sm[sheet_name])
    is_livrari = sheet_name == "Livrari"
    is_note = sheet_name == "TVA_NoteContabile"

    for rn, v in rows:
        if rn < 12:
            continue
        if is_livrari:
            code = v.get("E", "")
            inactive = v.get("F", "").lower() == "x"
            short_code = v.get("G", "")
            desc_ro = v.get("H", "")
            desc_en = v.get("I", "")
            rate = v.get("L", "")
            d300 = v.get("A", "")
        elif is_note:
            code = v.get("D", "")
            inactive = v.get("E", "").lower() == "x"
            short_code = v.get("F", "")
            desc_ro = v.get("G", "")
            desc_en = v.get("H", "")
            rate = v.get("J", "")
            d300 = v.get("A", "")
        else:
            code = v.get("D", "")
            inactive = v.get("E", "").lower() == "x"
            short_code = v.get("F", "")
            desc_ro = v.get("G", "")
            desc_en = v.get("H", "")
            rate = v.get("I", "")
            d300 = v.get("A", "")

        # Valid 6-digit VAT tax code (or 3-digit group skipped)
        if not re.match(r"^\d{6}$", code):
            continue
        items.append({
            "code": code,
            "shortCode": short_code,
            "descRo": desc_ro,
            "descEn": desc_en,
            "rate": rate,
            "category": category,
            "d300": d300,
            "inactive": inactive,
        })
    return items


def extract_plan(z, ss, sm, sheet_name, code_col, ro_col, en_col=None, start_row=10):
    items = []
    if sheet_name not in sm:
        return items
    rows = read_sheet_rows(z, ss, sm[sheet_name])
    seen = set()
    for rn, v in rows:
        if rn < start_row:
            continue
        code = v.get(code_col, "").strip()
        desc_ro = v.get(ro_col, "").strip()
        desc_en = v.get(en_col, "").strip() if en_col else ""
        if not code or not desc_ro:
            continue
        # Skip header/class labels if they aren't numeric account codes
        if not re.match(r"^[0-9][0-9A-Za-z.\-]*$", code):
            continue
        if code in seen:
            continue
        seen.add(code)
        entry = {"code": code, "descRo": desc_ro}
        if desc_en:
            entry["descEn"] = desc_en
        items.append(entry)
    return items


def write_gz_json(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    raw = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    with gzip.open(path, "wb", compresslevel=9) as f:
        f.write(raw)
    gz_size = os.path.getsize(path)
    print(f"  wrote {os.path.basename(path):30s} raw={len(raw):>9,d} B  gz={gz_size:>8,d} B")


def main():
    xlsx_path = (
        sys.argv[1]
        if len(sys.argv) > 1
        else "/Users/cristeaflorianvictor/Developer/FacturaFlow-Suite/RO_SAFT_SchemaDefCod_16.02.2026.xlsx"
    )
    out_dir = (
        sys.argv[2]
        if len(sys.argv) > 2
        else "/Users/cristeaflorianvictor/Developer/FacturaFlow-Suite/Tools/D406-Viewer/internal/nomenclatures/data"
    )

    print(f"Reading {xlsx_path} ...")
    z, ss, sm = load_xlsx(xlsx_path)

    # 1. HeaderComment & TaxAccountingBasis (from 1. Header)
    header_comments = [
        {"code": "L", "descRo": "Declarație lunară", "descEn": "Monthly return"},
        {"code": "T", "descRo": "Declarație trimestrială", "descEn": "Quarterly return"},
        {"code": "A", "descRo": "Declarație anuală (Active)", "descEn": "Annual return (Assets)"},
        {"code": "C", "descRo": "Declarație la cerere (Stocuri)", "descEn": "On-request return (Stocks)"},
        {"code": "NL", "descRo": "Nerezidenți lunar / ONG cu cod TVA economic", "descEn": "Non-residents monthly / NGO with VAT"},
        {"code": "NT", "descRo": "Nerezidenți trimestrial", "descEn": "Non-residents quarterly"},
        {"code": "D", "descRo": "Declarație rectificativă (dacă e aplicabil)", "descEn": "Rectifying return"},
    ]

    tax_accounting_basis = [
        {"code": "A", "descRo": "Contabilitatea angajamentelor — Societăți comerciale generale (OMFP 1802/2014)", "descEn": "Accounting — General commercial companies"},
        {"code": "I", "descRo": "Contabilitatea facturilor — Nerezidenți / Decont special TVA", "descEn": "Invoice Accounting — Non-residents"},
        {"code": "IFRS", "descRo": "Societăți comerciale care aplică IFRS (OMFP 2844/2016)", "descEn": "General commercial companies applying IFRS"},
        {"code": "BANK", "descRo": "Instituții de credit și bănci", "descEn": "Credit institutions and banks"},
        {"code": "IFN", "descRo": "Instituții financiare nebancare (Reg. BNR 17/2015)", "descEn": "Non-bank financial institutions"},
        {"code": "INSURANCE", "descRo": "Societăți de asigurări", "descEn": "Insurance companies"},
        {"code": "NORMA39", "descRo": "Societăți de leasing și investiții financiare (Norma ASF 39/2015)", "descEn": "Leasing and financial companies (IFRS Norma 39)"},
        {"code": "NORMA36", "descRo": "Societăți de brokeraj de asigurări/reasigurări (Norma ASF 36/2015)", "descEn": "Insurance brokerage companies (Norma 36)"},
        {"code": "NORMA14", "descRo": "Societăți din domeniul pensiilor private (Norma ASF 14/2015)", "descEn": "Private pension companies (Norma 14)"},
        {"code": "ONG", "descRo": "Persoane juridice fără scop patrimonial (OMFP 3103/2017)", "descEn": "Non-profit entities (ONG)"},
        {"code": "ONGE", "descRo": "ONG cu cod de TVA pentru activitate economică (OMFP 3103/2017)", "descEn": "NGO with VAT code for economic activity"},
        {"code": "BNR6", "descRo": "Instituții de plată, societăți financiare nebancare (Ordin BNR 6/2015)", "descEn": "Payment institutions (BNR Order 6/2015)"},
    ]

    # 2. TAX-IMP - Impozite
    tax_types = []
    for rn, v in read_sheet_rows(z, ss, sm["TAX-IMP - Impozite"]):
        if rn < 11:
            continue
        code = v.get("B", "")
        if not re.match(r"^\d{3,4}$", code):
            continue
        tax_types.append({
            "code": code,
            "descRo": v.get("C", ""),
            "descEn": v.get("D", ""),
            "budget": v.get("E", ""),
        })

    # 3. TAX-IMP - Bugete
    budgets = []
    for rn, v in read_sheet_rows(z, ss, sm["TAX-IMP - Bugete"]):
        if rn < 11:
            continue
        code = v.get("B", "")
        if not re.match(r"^\d+$", code):
            continue
        budgets.append({"code": code, "descRo": v.get("C", "")})

    # 4. ISO3166-1A2 - RO Dept Codes
    ro_regions = []
    for rn, v in read_sheet_rows(z, ss, sm["ISO3166-1A2 - RO Dept Codes"]):
        if rn < 23:
            continue
        code = v.get("A", "")
        if not re.match(r"^RO-[A-Z]{1,2}$", code):
            continue
        ro_regions.append({
            "code": code,
            "descRo": v.get("B", ""),
            "category": v.get("C", ""),
        })

    # 5. ISO3166-2-CountryCodes
    countries = []
    for rn, v in read_sheet_rows(z, ss, sm["ISO3166-2-CountryCodes"]):
        if rn < 21:
            continue
        code = v.get("A", "")
        if not re.match(r"^[A-Z]{2}$", code):
            continue
        countries.append({
            "code": code,
            "descRo": v.get("B", ""),
            "descEn": v.get("B", ""),
        })

    # 6. ISO4217CurrCodes
    currencies = []
    for rn, v in read_sheet_rows(z, ss, sm["ISO4217CurrCodes"]):
        if rn < 18:
            continue
        code = v.get("A", "")
        if not re.match(r"^[A-Z]{3}$", code):
            continue
        currencies.append({
            "code": code,
            "numeric": v.get("B", ""),
            "decimals": v.get("C", "2"),
            "descRo": v.get("D", ""),
            "locations": v.get("E", ""),
        })

    # 7. Nom_Tipuri_facturi
    invoice_types = []
    for rn, v in read_sheet_rows(z, ss, sm["Nom_Tipuri_facturi"]):
        if rn < 13:
            continue
        code = v.get("A", "")
        if not re.match(r"^\d{2,4}$", code):
            continue
        invoice_types.append({
            "code": code,
            "descEn": v.get("B", ""),
            "categoryEn": v.get("C", ""),
            "descRo": v.get("D", "") or v.get("B", ""),
            "categoryRo": v.get("E", ""),
        })

    # 8. Nom_Mecanisme_plati
    payment_mechanisms = []
    payment_methods_map = {}
    for rn, v in read_sheet_rows(z, ss, sm["Nom_Mecanisme_plati"]):
        if rn < 14:
            continue
        mech = v.get("A", "")
        method = v.get("B", "")
        if not re.match(r"^\d{1,3}$", mech):
            continue
        mech_padded = mech.zfill(2) if len(mech) == 1 else mech
        payment_mechanisms.append({
            "code": mech,
            "codePadded": mech_padded,
            "methodCode": method,
            "methodDescRo": v.get("F", ""),
            "descRo": v.get("G", "") or v.get("D", ""),
            "descEn": v.get("D", ""),
        })
        if method and method not in payment_methods_map:
            payment_methods_map[method] = {
                "code": method,
                "descRo": v.get("F", "") or v.get("C", ""),
                "descEn": v.get("C", ""),
            }
    payment_methods = sorted(payment_methods_map.values(), key=lambda x: x["code"])

    # 9. VAT codes across all 10 VAT sheets
    vat_sheets = [
        ("Livrari", "Livrări / Vânzări (310)"),
        ("Achizitii ded 100%", "Achiziții ded. 100% (300)"),
        ("Achizitii ded 50%_baserate", "Achiziții ded. 50% pro-rata (320)"),
        ("Achizitii ded 50%_not_known", "Achiziții ded. 50% nedeterminat (330)"),
        ("Achizitii ded 50%", "Achiziții ded. 50% (340)"),
        ("Achizitii neded 50%", "Achiziții neded. 50% (390)"),
        ("Achizitii neded", "Achiziții nedeductibile (350)"),
        ("Achizitii baserate", "Achiziții pro-rata (360)"),
        ("Achizitii not known", "Achiziții nedeterminat (370)"),
        ("TVA_NoteContabile", "Note Contabile TVA (380)"),
    ]
    vat_codes = []
    seen_vat = set()
    for sname, cat in vat_sheets:
        for item in extract_vat_sheet(z, ss, sm, sname, cat):
            if item["code"] not in seen_vat:
                seen_vat.add(item["code"])
                vat_codes.append(item)

    # 10. WHT - nomenclator
    wht_codes = []
    for rn, v in read_sheet_rows(z, ss, sm["WHT - nomenclator"]):
        if rn < 7:
            continue
        code = v.get("B", "")
        if not re.match(r"^\d{6}$", code):
            continue
        wht_codes.append({
            "code": code,
            "taxType": v.get("C", ""),
            "descRo": v.get("D", ""),
            "legalBasis": v.get("F", ""),
            "declaration": v.get("G", ""),
            "rate": v.get("H", ""),
        })

    # 11. Nomenclator stocuri (MovementType)
    stock_movements = []
    for rn, v in read_sheet_rows(z, ss, sm["Nomenclator stocuri"]):
        if rn < 14:
            continue
        code = v.get("A", "")
        if not re.match(r"^\d{1,4}$", code):
            continue
        stock_movements.append({
            "code": code,
            "descRo": v.get("B", ""),
            "descEn": v.get("C", ""),
        })

    # 12. Nomenclator imobilizari (AssetTransactionType)
    asset_movements = []
    for rn, v in read_sheet_rows(z, ss, sm["Nomenclator imobilizari"]):
        if rn < 14:
            continue
        code = v.get("A", "")
        if not re.match(r"^\d{1,4}$", code):
            continue
        asset_movements.append({
            "code": code,
            "descRo": v.get("B", ""),
            "descEn": v.get("C", ""),
        })

    # 13. Nomenclator_Regim_fiscal
    tax_regimes = []
    for rn, v in read_sheet_rows(z, ss, sm["Nomenclator_Regim_fiscal"]):
        if rn < 13:
            continue
        code = v.get("B", "")
        if not re.match(r"^\d{4,9}$", code):
            continue
        tax_regimes.append({
            "code": code,
            "descRo": v.get("C", ""),
            "descEn": v.get("D", ""),
        })

    # 14. SAFT_Nomenclator_StockChar
    stock_characteristics = []
    for rn, v in read_sheet_rows(z, ss, sm["SAFT_Nomenclator_StockChar"]):
        if rn < 18:
            continue
        code = v.get("B", "")
        if not code:
            continue
        stock_characteristics.append({
            "code": code,
            "descRo": v.get("C", ""),
            "descEn": v.get("D", ""),
        })

    # 15. Nom_asig
    insurance_classes = []
    for rn, v in read_sheet_rows(z, ss, sm["Nom_asig"]):
        if rn < 9:
            continue
        code = v.get("A", "")
        desc = v.get("B", "")
        if not code or not desc or code.lower().startswith("cod"):
            continue
        insurance_classes.append({"code": code, "descRo": desc})

    # 16. IBAN-ISO13616-1997
    iban_formats = []
    for rn, v in read_sheet_rows(z, ss, sm["IBAN-ISO13616-1997"]):
        if rn < 16:
            continue
        country = v.get("A", "")
        chars = v.get("B", "")
        if not country or not re.match(r"^\d+$", chars):
            continue
        iban_formats.append({
            "country": country,
            "length": int(chars),
            "bbanFormat": v.get("C", ""),
            "fields": v.get("D", ""),
        })

    # 17. CatalogActive
    catalog_active = []
    for rn, v in read_sheet_rows(z, ss, sm["CatalogActive"]):
        if rn < 7:
            continue
        code = v.get("A", "")
        desc = v.get("B", "")
        if not code or not desc or not re.match(r"^\d+(\.\d+)*\.?$", code):
            continue
        catalog_active.append({
            "code": code.rstrip("."),
            "descRo": desc,
            "lifeYears": v.get("C", ""),
        })

    # 18. Unitati_masura
    uoms = []
    seen_uom = set()
    for rn, v in read_sheet_rows(z, ss, sm["Unitati_masura"]):
        if rn < 12:
            continue
        code = v.get("B", "")
        if not code or code in seen_uom:
            continue
        seen_uom.add(code)
        uoms.append({
            "code": code,
            "descEn": v.get("C", ""),
            "descRo": v.get("D", "") or v.get("C", ""),
            "source": v.get("A", ""),
        })

    # 19. NC8_2022_TARIC3 rev 2026
    nc8 = []
    seen_nc8 = set()
    for rn, v in read_sheet_rows(z, ss, sm["NC8_2022_TARIC3 rev 2026"]):
        if rn < 20:
            continue
        code = v.get("A", "")
        if not code or not re.match(r"^\d{1,8}$", code):
            continue
        if code in seen_nc8:
            continue
        seen_nc8.add(code)
        entry = {
            "code": code,
            "descRo": v.get("B", ""),
        }
        if v.get("C"):
            entry["descEn"] = v.get("C")
        if v.get("D"):
            entry["su"] = v.get("D")
        nc8.append(entry)

    # 20. Chart of Accounts (all 10 official plans)
    chart_of_accounts = {
        "A": {
            "name": "Plan Conturi Societăți Comerciale (OMFP 1802/2014)",
            "sheet": "PlanConturiBalSocCom",
            "accounts": extract_plan(z, ss, sm, "PlanConturiBalSocCom", "A", "B", "C", 13),
        },
        "IFRS": {
            "name": "Plan Conturi Societăți Comerciale IFRS (OMFP 2844/2016)",
            "sheet": "PlanConturiIFRS",
            "accounts": extract_plan(z, ss, sm, "PlanConturiIFRS", "A", "B", "C", 13),
        },
        "BANK": {
            "name": "Plan Conturi Bănci / Instituții de Credit",
            "sheet": "PlanConturiBanci",
            "accounts": extract_plan(z, ss, sm, "PlanConturiBanci", "C", "D", None, 9),
        },
        "IFN": {
            "name": "Plan Conturi Instituții Financiare Nebancare (IFN)",
            "sheet": "PlanConturiNebancare",
            "accounts": extract_plan(z, ss, sm, "PlanConturiNebancare", "C", "D", None, 9),
        },
        "NORMA39": {
            "name": "Plan Conturi Leasing / IFRS Norma 39 ASF",
            "sheet": "PlanConturiIFRS_Norma39",
            "accounts": extract_plan(z, ss, sm, "PlanConturiIFRS_Norma39", "B", "C", "D", 13),
        },
        "INSURANCE": {
            "name": "Plan Conturi Societăți de Asigurări",
            "sheet": "PlanConturiSocAsigurari",
            "accounts": extract_plan(z, ss, sm, "PlanConturiSocAsigurari", "A", "B", "D", 12),
        },
        "NORMA36": {
            "name": "Plan Conturi Societăți de Brokeraj (Norma 36 ASF)",
            "sheet": "PlanConturi_Norma36",
            "accounts": extract_plan(z, ss, sm, "PlanConturi_Norma36", "B", "C", "D", 11),
        },
        "NORMA14": {
            "name": "Plan Conturi Pensii Private (Norma 14 ASF)",
            "sheet": "PlanConturi_Norma14",
            "accounts": extract_plan(z, ss, sm, "PlanConturi_Norma14", "A", "B", "C", 7),
        },
        "ONG": {
            "name": "Plan Conturi ONG (OMFP 3103/2017)",
            "sheet": "PlanConturiONG",
            "accounts": extract_plan(z, ss, sm, "PlanConturiONG", "B", "C", None, 13),
        },
        "BNR6": {
            "name": "Plan Conturi Instituții de Plată (Ordin BNR 6/2015)",
            "sheet": "PlanConturiBNR - ordin 6",
            "accounts": extract_plan(z, ss, sm, "PlanConturiBNR - ordin 6", "B", "C", None, 9),
        },
    }

    core = {
        "sourceFile": os.path.basename(xlsx_path),
        "schemaVersion": "4.1.16 (16.02.2026)",
        "headerComments": header_comments,
        "taxAccountingBasis": tax_accounting_basis,
        "taxTypes": tax_types,
        "budgets": budgets,
        "roRegions": ro_regions,
        "countries": countries,
        "currencies": currencies,
        "invoiceTypes": invoice_types,
        "paymentMethods": payment_methods,
        "paymentMechanisms": payment_mechanisms,
        "vatCodes": vat_codes,
        "whtCodes": wht_codes,
        "stockMovements": stock_movements,
        "assetMovements": asset_movements,
        "taxRegimes": tax_regimes,
        "stockCharacteristics": stock_characteristics,
        "insuranceClasses": insurance_classes,
        "ibanFormats": iban_formats,
        "catalogActive": catalog_active,
    }

    print("\nSummary of extracted items:")
    for k, v in core.items():
        if isinstance(v, list):
            print(f"  {k:24s}: {len(v):>6,d}")
    print(f"  {'uoms':24s}: {len(uoms):>6,d}")
    print(f"  {'nc8':24s}: {len(nc8):>6,d}")
    for plan_key, plan in chart_of_accounts.items():
        print(f"  plan[{plan_key:10s}]        : {len(plan['accounts']):>6,d}")

    print("\nWriting compressed JSON assets:")
    write_gz_json(os.path.join(out_dir, "core.json.gz"), core)
    write_gz_json(os.path.join(out_dir, "uom.json.gz"), uoms)
    write_gz_json(os.path.join(out_dir, "nc8.json.gz"), nc8)
    write_gz_json(os.path.join(out_dir, "chart_of_accounts.json.gz"), chart_of_accounts)
    print("Done!")


if __name__ == "__main__":
    main()
