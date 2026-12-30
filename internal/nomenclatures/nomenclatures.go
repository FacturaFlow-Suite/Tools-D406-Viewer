package nomenclatures

import (
	"bytes"
	"compress/gzip"
	"embed"
	"encoding/json"
	"fmt"
	"sort"
	"strings"
	"sync"
)

//go:embed data/*.json.gz
var dataFS embed.FS

// Entry is a generic searchable nomenclature row for the UI browser.
type Entry struct {
	Code    string
	NameRO  string
	NameEN  string
	Extra   string
	Status  string
}

type CodeDesc struct {
	Code   string `json:"code"`
	DescRO string `json:"descRo"`
	DescEN string `json:"descEn"`
}

type TaxType struct {
	Code   string `json:"code"`
	DescRO string `json:"descRo"`
	DescEN string `json:"descEn"`
	Budget string `json:"budget"`
}

type Region struct {
	Code     string `json:"code"`
	DescRO   string `json:"descRo"`
	Category string `json:"category"`
}

type Currency struct {
	Code      string `json:"code"`
	Numeric   string `json:"numeric"`
	Decimals  string `json:"decimals"`
	DescRO    string `json:"descRo"`
	Locations string `json:"locations"`
}

type InvoiceType struct {
	Code       string `json:"code"`
	DescEN     string `json:"descEn"`
	CategoryEN string `json:"categoryEn"`
	DescRO     string `json:"descRo"`
	CategoryRO string `json:"categoryRo"`
}

type PaymentMechanism struct {
	Code         string `json:"code"`
	CodePadded   string `json:"codePadded"`
	MethodCode   string `json:"methodCode"`
	MethodDescRO string `json:"methodDescRo"`
	DescRO       string `json:"descRo"`
	DescEN       string `json:"descEn"`
}

type VATCode struct {
	Code      string `json:"code"`
	ShortCode string `json:"shortCode"`
	DescRO    string `json:"descRo"`
	DescEN    string `json:"descEn"`
	Rate      string `json:"rate"`
	Category  string `json:"category"`
	D300      string `json:"d300"`
	Inactive  bool   `json:"inactive"`
}

type WHTCode struct {
	Code        string `json:"code"`
	TaxType     string `json:"taxType"`
	DescRO      string `json:"descRo"`
	LegalBasis  string `json:"legalBasis"`
	Declaration string `json:"declaration"`
	Rate        string `json:"rate"`
}

type IBANFormat struct {
	Country    string `json:"country"`
	Length     int    `json:"length"`
	BBANFormat string `json:"bbanFormat"`
	Fields     string `json:"fields"`
}

type CatalogActiveItem struct {
	Code      string `json:"code"`
	DescRO    string `json:"descRo"`
	LifeYears string `json:"lifeYears"`
}

type UOMItem struct {
	Code   string `json:"code"`
	DescEN string `json:"descEn"`
	DescRO string `json:"descRo"`
	Source string `json:"source"`
}

type NC8Item struct {
	Code   string `json:"code"`
	DescRO string `json:"descRo"`
	DescEN string `json:"descEn"`
	SU     string `json:"su"`
}

type AccountPlan struct {
	Name     string     `json:"name"`
	Sheet    string     `json:"sheet"`
	Accounts []CodeDesc `json:"accounts"`
}

type CoreData struct {
	SourceFile           string              `json:"sourceFile"`
	SchemaVersion        string              `json:"schemaVersion"`
	HeaderComments       []CodeDesc          `json:"headerComments"`
	TaxAccountingBasis   []CodeDesc          `json:"taxAccountingBasis"`
	TaxTypes             []TaxType           `json:"taxTypes"`
	Budgets              []CodeDesc          `json:"budgets"`
	RORegions            []Region            `json:"roRegions"`
	Countries            []CodeDesc          `json:"countries"`
	Currencies           []Currency          `json:"currencies"`
	InvoiceTypes         []InvoiceType       `json:"invoiceTypes"`
	PaymentMethods       []CodeDesc          `json:"paymentMethods"`
	PaymentMechanisms    []PaymentMechanism  `json:"paymentMechanisms"`
	VATCodes             []VATCode           `json:"vatCodes"`
	WHTCodes             []WHTCode           `json:"whtCodes"`
	StockMovements       []CodeDesc          `json:"stockMovements"`
	AssetMovements       []CodeDesc          `json:"assetMovements"`
	TaxRegimes           []CodeDesc          `json:"taxRegimes"`
	StockCharacteristics []CodeDesc          `json:"stockCharacteristics"`
	InsuranceClasses     []CodeDesc          `json:"insuranceClasses"`
	IBANFormats          []IBANFormat        `json:"ibanFormats"`
	CatalogActive        []CatalogActiveItem `json:"catalogActive"`
}

type CatalogInfo struct {
	ID    string
	Title string
	Count int
}

type Store struct {
	Core  CoreData
	UOMs  []UOMItem
	NC8   []NC8Item
	Plans map[string]AccountPlan

	headerCommentMap map[string]CodeDesc
	taxBasisMap      map[string]CodeDesc
	taxTypeMap       map[string]TaxType
	countryMap       map[string]CodeDesc
	roRegionMap      map[string]Region
	currencyMap      map[string]Currency
	invoiceTypeMap   map[string]InvoiceType
	payMethodMap     map[string]CodeDesc
	payMechMap       map[string]PaymentMechanism
	vatMap           map[string]VATCode
	whtMap           map[string]WHTCode
	stockMoveMap     map[string]CodeDesc
	assetMoveMap     map[string]CodeDesc
	taxRegimeMap     map[string]CodeDesc
	stockCharMap     map[string]CodeDesc
	uomMap           map[string]UOMItem
	nc8Map           map[string]NC8Item
	planMaps         map[string]map[string]CodeDesc
}

var (
	defaultStore *Store
	loadOnce     sync.Once
	loadErr      error
)

func Default() (*Store, error) {
	loadOnce.Do(func() {
		defaultStore, loadErr = loadStore()
	})
	return defaultStore, loadErr
}

func readGzipJSON(path string, dst any) error {
	raw, err := dataFS.ReadFile(path)
	if err != nil {
		return fmt.Errorf("read %s: %w", path, err)
	}
	gr, err := gzip.NewReader(bytes.NewReader(raw))
	if err != nil {
		return fmt.Errorf("gzip %s: %w", path, err)
	}
	defer gr.Close()
	if err := json.NewDecoder(gr).Decode(dst); err != nil {
		return fmt.Errorf("decode %s: %w", path, err)
	}
	return nil
}

func loadStore() (*Store, error) {
	s := &Store{
		Plans:            make(map[string]AccountPlan),
		headerCommentMap: make(map[string]CodeDesc),
		taxBasisMap:      make(map[string]CodeDesc),
		taxTypeMap:       make(map[string]TaxType),
		countryMap:       make(map[string]CodeDesc),
		roRegionMap:      make(map[string]Region),
		currencyMap:      make(map[string]Currency),
		invoiceTypeMap:   make(map[string]InvoiceType),
		payMethodMap:     make(map[string]CodeDesc),
		payMechMap:       make(map[string]PaymentMechanism),
		vatMap:           make(map[string]VATCode),
		whtMap:           make(map[string]WHTCode),
		stockMoveMap:     make(map[string]CodeDesc),
		assetMoveMap:     make(map[string]CodeDesc),
		taxRegimeMap:     make(map[string]CodeDesc),
		stockCharMap:     make(map[string]CodeDesc),
		uomMap:           make(map[string]UOMItem),
		nc8Map:           make(map[string]NC8Item),
		planMaps:         make(map[string]map[string]CodeDesc),
	}

	if err := readGzipJSON("data/core.json.gz", &s.Core); err != nil {
		return nil, err
	}
	if err := readGzipJSON("data/uom.json.gz", &s.UOMs); err != nil {
		return nil, err
	}
	if err := readGzipJSON("data/nc8.json.gz", &s.NC8); err != nil {
		return nil, err
	}
	if err := readGzipJSON("data/chart_of_accounts.json.gz", &s.Plans); err != nil {
		return nil, err
	}

	for _, x := range s.Core.HeaderComments {
		s.headerCommentMap[strings.ToUpper(x.Code)] = x
	}
	for _, x := range s.Core.TaxAccountingBasis {
		s.taxBasisMap[strings.ToUpper(x.Code)] = x
	}
	for _, x := range s.Core.TaxTypes {
		s.taxTypeMap[x.Code] = x
	}
	for _, x := range s.Core.Countries {
		s.countryMap[strings.ToUpper(x.Code)] = x
	}
	for _, x := range s.Core.RORegions {
		s.roRegionMap[strings.ToUpper(x.Code)] = x
	}
	for _, x := range s.Core.Currencies {
		s.currencyMap[strings.ToUpper(x.Code)] = x
	}
	for _, x := range s.Core.InvoiceTypes {
		s.invoiceTypeMap[x.Code] = x
	}
	for _, x := range s.Core.PaymentMethods {
		s.payMethodMap[x.Code] = x
	}
	for _, x := range s.Core.PaymentMechanisms {
		s.payMechMap[x.Code] = x
		if x.CodePadded != "" {
			s.payMechMap[x.CodePadded] = x
		}
	}
	for _, x := range s.Core.VATCodes {
		s.vatMap[x.Code] = x
	}
	for _, x := range s.Core.WHTCodes {
		s.whtMap[x.Code] = x
	}
	for _, x := range s.Core.StockMovements {
		s.stockMoveMap[x.Code] = x
	}
	for _, x := range s.Core.AssetMovements {
		s.assetMoveMap[x.Code] = x
	}
	for _, x := range s.Core.TaxRegimes {
		s.taxRegimeMap[x.Code] = x
	}
	for _, x := range s.Core.StockCharacteristics {
		s.stockCharMap[x.Code] = x
	}
	for _, x := range s.UOMs {
		s.uomMap[x.Code] = x
	}
	for _, x := range s.NC8 {
		s.nc8Map[x.Code] = x
	}
	for k, p := range s.Plans {
		m := make(map[string]CodeDesc, len(p.Accounts))
		for _, a := range p.Accounts {
			m[a.Code] = a
		}
		s.planMaps[k] = m
	}

	return s, nil
}

// Lookup helpers

func (s *Store) LookupHeaderComment(code string) (CodeDesc, bool) {
	v, ok := s.headerCommentMap[strings.ToUpper(strings.TrimSpace(code))]
	return v, ok
}

func (s *Store) LookupTaxBasis(code string) (CodeDesc, bool) {
	v, ok := s.taxBasisMap[strings.ToUpper(strings.TrimSpace(code))]
	return v, ok
}

func (s *Store) LookupTaxType(code string) (TaxType, bool) {
	v, ok := s.taxTypeMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupCountry(code string) (CodeDesc, bool) {
	v, ok := s.countryMap[strings.ToUpper(strings.TrimSpace(code))]
	return v, ok
}

func (s *Store) LookupRORegion(code string) (Region, bool) {
	v, ok := s.roRegionMap[strings.ToUpper(strings.TrimSpace(code))]
	return v, ok
}

func (s *Store) LookupCurrency(code string) (Currency, bool) {
	v, ok := s.currencyMap[strings.ToUpper(strings.TrimSpace(code))]
	return v, ok
}

func (s *Store) LookupInvoiceType(code string) (InvoiceType, bool) {
	v, ok := s.invoiceTypeMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupPaymentMethod(code string) (CodeDesc, bool) {
	c := strings.TrimSpace(code)
	if v, ok := s.payMethodMap[c]; ok {
		return v, true
	}
	if m, ok := s.payMechMap[c]; ok {
		return CodeDesc{Code: m.Code, DescRO: m.DescRO, DescEN: m.DescEN}, true
	}
	return CodeDesc{}, false
}

func (s *Store) LookupVAT(code string) (VATCode, bool) {
	v, ok := s.vatMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupWHT(code string) (WHTCode, bool) {
	v, ok := s.whtMap[strings.TrimSpace(code)]
	return v, ok
}

// LookupTaxCode checks VAT, WHT, and special "000000" / "0" codes.
func (s *Store) LookupTaxCode(code string) (desc string, inactive bool, ok bool) {
	c := strings.TrimSpace(code)
	if c == "" || c == "000000" || c == "0" {
		return "Fără taxă / Scutit / Neaplicabil", false, true
	}
	if v, found := s.vatMap[c]; found {
		return v.DescRO, v.Inactive, true
	}
	if w, found := s.whtMap[c]; found {
		return w.DescRO, false, true
	}
	return "", false, false
}

func (s *Store) LookupUOM(code string) (UOMItem, bool) {
	v, ok := s.uomMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupNC8(code string) (NC8Item, bool) {
	v, ok := s.nc8Map[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupStockMovement(code string) (CodeDesc, bool) {
	v, ok := s.stockMoveMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupAssetMovement(code string) (CodeDesc, bool) {
	v, ok := s.assetMoveMap[strings.TrimSpace(code)]
	return v, ok
}

func (s *Store) LookupStandardAccount(basis, code string) (CodeDesc, bool) {
	b := strings.ToUpper(strings.TrimSpace(basis))
	if b == "ONGE" {
		b = "ONG"
	}
	if b == "" {
		b = "A"
	}
	m, ok := s.planMaps[b]
	if !ok {
		m = s.planMaps["A"]
	}
	v, found := m[strings.TrimSpace(code)]
	return v, found
}

// Catalogs returns all available ANAF nomenclatures for the explorer view.
func (s *Store) Catalogs() []CatalogInfo {
	cats := []CatalogInfo{
		{ID: "vat", Title: "Coduri Taxă TVA (Livrări, Achiziții, Note)", Count: len(s.Core.VATCodes)},
		{ID: "wht", Title: "Coduri Taxă WHT (Reținere la Sursă)", Count: len(s.Core.WHTCodes)},
		{ID: "tax_types", Title: "Impozite și Taxe (TAX-IMP)", Count: len(s.Core.TaxTypes)},
		{ID: "invoice_types", Title: "Tipuri Facturi (EN16931)", Count: len(s.Core.InvoiceTypes)},
		{ID: "payment_mechanisms", Title: "Mecanisme și Metode de Plată", Count: len(s.Core.PaymentMechanisms)},
		{ID: "uom", Title: "Unități de Măsură (UM)", Count: len(s.UOMs)},
		{ID: "nc8", Title: "Coduri NC8 / TARIC3 (rev. 2026)", Count: len(s.NC8)},
		{ID: "catalog_active", Title: "Catalog Active Fixe (HG 2139)", Count: len(s.Core.CatalogActive)},
		{ID: "stock_movements", Title: "Mișcări de Stocuri (MovementType)", Count: len(s.Core.StockMovements)},
		{ID: "asset_movements", Title: "Mișcări de Active (AssetTransactionType)", Count: len(s.Core.AssetMovements)},
		{ID: "header_comments", Title: "Tip Declarație (HeaderComment)", Count: len(s.Core.HeaderComments)},
		{ID: "tax_basis", Title: "Bază Contabilă (TaxAccountingBasis)", Count: len(s.Core.TaxAccountingBasis)},
		{ID: "tax_regimes", Title: "Regimuri Fiscale", Count: len(s.Core.TaxRegimes)},
		{ID: "stock_chars", Title: "Caracteristici Stocuri", Count: len(s.Core.StockCharacteristics)},
		{ID: "countries", Title: "Țări (ISO 3166-1 alpha-2)", Count: len(s.Core.Countries)},
		{ID: "ro_regions", Title: "Județe România (ISO 3166-2:RO)", Count: len(s.Core.RORegions)},
		{ID: "currencies", Title: "Valute (ISO 4217)", Count: len(s.Core.Currencies)},
		{ID: "budgets", Title: "Categorii de Bugete", Count: len(s.Core.Budgets)},
		{ID: "insurance_classes", Title: "Clase de Asigurare", Count: len(s.Core.InsuranceClasses)},
		{ID: "iban_formats", Title: "Formate IBAN (ISO 13616)", Count: len(s.Core.IBANFormats)},
	}

	planKeys := make([]string, 0, len(s.Plans))
	for k := range s.Plans {
		planKeys = append(planKeys, k)
	}
	sort.Strings(planKeys)
	for _, k := range planKeys {
		p := s.Plans[k]
		cats = append(cats, CatalogInfo{
			ID:    "plan:" + k,
			Title: fmt.Sprintf("Plan Conturi [%s] — %s", k, p.Name),
			Count: len(p.Accounts),
		})
	}
	return cats
}

// Search returns matching entries in a given catalog.
func (s *Store) Search(catalogID, query string) []Entry {
	q := strings.ToLower(strings.TrimSpace(query))
	match := func(parts ...string) bool {
		if q == "" {
			return true
		}
		for _, p := range parts {
			if strings.Contains(strings.ToLower(p), q) {
				return true
			}
		}
		return false
	}

	var out []Entry

	if strings.HasPrefix(catalogID, "plan:") {
		key := strings.TrimPrefix(catalogID, "plan:")
		if p, ok := s.Plans[key]; ok {
			for _, a := range p.Accounts {
				if match(a.Code, a.DescRO, a.DescEN) {
					out = append(out, Entry{Code: a.Code, NameRO: a.DescRO, NameEN: a.DescEN, Extra: key})
				}
			}
		}
		return out
	}

	switch catalogID {
	case "vat":
		for _, v := range s.Core.VATCodes {
			if match(v.Code, v.ShortCode, v.DescRO, v.DescEN, v.Category, v.Rate) {
				st := "Activ"
				if v.Inactive {
					st = "Inactiv"
				}
				extra := v.Category
				if v.Rate != "" {
					extra = fmt.Sprintf("%s%% | %s", v.Rate, v.Category)
				}
				out = append(out, Entry{Code: v.Code, NameRO: v.DescRO, NameEN: v.DescEN, Extra: extra, Status: st})
			}
		}
	case "wht":
		for _, w := range s.Core.WHTCodes {
			if match(w.Code, w.TaxType, w.DescRO, w.LegalBasis, w.Rate) {
				out = append(out, Entry{
					Code:   w.Code,
					NameRO: w.DescRO,
					NameEN: w.LegalBasis,
					Extra:  fmt.Sprintf("Tip %s | Cotă %s", w.TaxType, w.Rate),
				})
			}
		}
	case "tax_types":
		for _, t := range s.Core.TaxTypes {
			if match(t.Code, t.DescRO, t.DescEN) {
				out = append(out, Entry{Code: t.Code, NameRO: t.DescRO, NameEN: t.DescEN, Extra: "Buget " + t.Budget})
			}
		}
	case "invoice_types":
		for _, it := range s.Core.InvoiceTypes {
			if match(it.Code, it.DescRO, it.DescEN, it.CategoryRO) {
				out = append(out, Entry{Code: it.Code, NameRO: it.DescRO, NameEN: it.DescEN, Extra: it.CategoryRO})
			}
		}
	case "payment_mechanisms":
		for _, pm := range s.Core.PaymentMechanisms {
			if match(pm.Code, pm.MethodCode, pm.DescRO, pm.DescEN, pm.MethodDescRO) {
				out = append(out, Entry{
					Code:   pm.CodePadded,
					NameRO: pm.DescRO,
					NameEN: pm.DescEN,
					Extra:  fmt.Sprintf("Metodă: %s (%s)", pm.MethodCode, pm.MethodDescRO),
				})
			}
		}
	case "uom":
		for _, u := range s.UOMs {
			if match(u.Code, u.DescRO, u.DescEN) {
				out = append(out, Entry{Code: u.Code, NameRO: u.DescRO, NameEN: u.DescEN, Extra: u.Source})
			}
		}
	case "nc8":
		for _, n := range s.NC8 {
			if match(n.Code, n.DescRO, n.DescEN) {
				out = append(out, Entry{Code: n.Code, NameRO: n.DescRO, NameEN: n.DescEN, Extra: n.SU})
			}
		}
	case "catalog_active":
		for _, c := range s.Core.CatalogActive {
			if match(c.Code, c.DescRO, c.LifeYears) {
				out = append(out, Entry{Code: c.Code, NameRO: c.DescRO, Extra: c.LifeYears + " ani"})
			}
		}
	case "stock_movements":
		for _, x := range s.Core.StockMovements {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "asset_movements":
		for _, x := range s.Core.AssetMovements {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "header_comments":
		for _, x := range s.Core.HeaderComments {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "tax_basis":
		for _, x := range s.Core.TaxAccountingBasis {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "tax_regimes":
		for _, x := range s.Core.TaxRegimes {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "stock_chars":
		for _, x := range s.Core.StockCharacteristics {
			if match(x.Code, x.DescRO, x.DescEN) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, NameEN: x.DescEN})
			}
		}
	case "countries":
		for _, x := range s.Core.Countries {
			if match(x.Code, x.DescRO) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO})
			}
		}
	case "ro_regions":
		for _, x := range s.Core.RORegions {
			if match(x.Code, x.DescRO, x.Category) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO, Extra: x.Category})
			}
		}
	case "currencies":
		for _, c := range s.Core.Currencies {
			if match(c.Code, c.DescRO, c.Locations, c.Numeric) {
				out = append(out, Entry{Code: c.Code, NameRO: c.DescRO, Extra: fmt.Sprintf("ISO %s | %s zec.", c.Numeric, c.Decimals)})
			}
		}
	case "budgets":
		for _, x := range s.Core.Budgets {
			if match(x.Code, x.DescRO) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO})
			}
		}
	case "insurance_classes":
		for _, x := range s.Core.InsuranceClasses {
			if match(x.Code, x.DescRO) {
				out = append(out, Entry{Code: x.Code, NameRO: x.DescRO})
			}
		}
	case "iban_formats":
		for _, f := range s.Core.IBANFormats {
			if match(f.Country, f.BBANFormat, f.Fields) {
				out = append(out, Entry{
					Code:   f.Country,
					NameRO: f.Fields,
					Extra:  fmt.Sprintf("%d car. | %s", f.Length, f.BBANFormat),
				})
			}
		}
	}
	return out
}
