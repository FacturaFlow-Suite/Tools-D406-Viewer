package saft

// SAF-T D406 full domain model covering Header, all 12 MasterFiles subsections,
// GeneralLedgerEntries, and all 5 SourceDocuments subsections.

type Document struct {
	Root            *XMLNode
	FileName        string
	FilePath        string
	Header          Header
	MasterFiles     MasterFiles
	GeneralLedger   GeneralLedger
	SourceDocuments SourceDocuments
	Audit           AuditReport
	Changelog       []ChangeEntry
}

type ChangeEntry struct {
	ID       int64
	Time     string
	Section  string
	Target   string
	Field    string
	OldValue string
	NewValue string
	UndoFn   func()
}

type Header struct {
	El                 *XMLNode
	CompEl             *XMLNode
	AddrEl             *XMLNode
	ContactEl          *XMLNode
	PersonEl           *XMLNode
	SelEl              *XMLNode
	BankEl             *XMLNode
	Version            string
	Country            string
	Region             string
	DateCreated        string
	SoftwareCompany    string
	SoftwareID         string
	SoftwareVersion    string
	Currency           string
	PeriodStart        string
	PeriodEnd          string
	HeaderComment      string
	SegmentIndex       string
	TotalSegments      string
	TaxAccountingBasis string
	TaxEntity          string
	Company            CompanyInfo
}

type CompanyInfo struct {
	CUI         string
	Name        string
	Street      string
	StreetNo    string
	City        string
	Region      string
	PostalCode  string
	Country     string
	Address     string
	FirstName   string
	LastName    string
	ContactName string
	Telephone   string
	Email       string
	IBAN        string
	IBANs       []string
}

type MasterFiles struct {
	El            *XMLNode
	Accounts      []*Account
	Taxonomies    []*TaxonomyElement
	Customers     []*Partner
	Suppliers     []*Partner
	Taxes         []*TaxEntry
	UOMs          []*UOMEntry
	AnalysisTypes []*AnalysisTypeEntry
	MovementTypes []*MovementTypeEntry
	Products      []*Product
	PhysicalStock []*PhysicalStockEntry
	Owners        []*OwnerEntry
	Assets        []*AssetEntry

	AccountMap  map[string]*Account
	CustomerMap map[string]*Partner
	SupplierMap map[string]*Partner
}

type Account struct {
	El              *XMLNode
	ID              string
	Description     string
	StandardAccID   string
	Type            string
	OpenDebit       float64
	OpenCredit      float64
	CloseDebit      float64
	CloseCredit     float64
	Variation       float64
	HasNonZero      bool
}

type TaxonomyElement struct {
	El          *XMLNode
	Reference   string
	Code        string
	ClusterID   string
	ClusterCtx  string
	AccountID   string
}

type Partner struct {
	El          *XMLNode
	CSEl        *XMLNode
	AddrEl      *XMLNode
	IsCustomer  bool
	ID          string
	RegNo       string
	Name        string
	City        string
	Country     string
	Address     string
	AccountID   string
	SelfBilling string
	OpenDebit   float64
	OpenCredit  float64
	CloseDebit  float64
	CloseCredit float64
	HasNonZero  bool
}

type TaxEntry struct {
	EntryEl        *XMLNode
	DetailEl       *XMLNode
	TaxType        string
	TaxCode        string
	Description    string
	EffectiveDate  string
	ExpirationDate string
	Percentage     float64
	BaseRate       float64
	Country        string
	Region         string
}

type UOMEntry struct {
	El          *XMLNode
	Code        string
	Description string
}

type AnalysisTypeEntry struct {
	El              *XMLNode
	AnalysisType    string
	TypeDescription string
	AnalysisID      string
	IDDescription   string
}

type MovementTypeEntry struct {
	El           *XMLNode
	MovementType string
	Description  string
}

type Product struct {
	El               *XMLNode
	Code             string
	GoodsServicesID  string
	ProductGroup     string
	Description      string
	CommodityCode    string
	ProductNumber    string
	ValuationMethod  string
	UOMBase          string
	UOMStandard      string
	ConversionFactor string
}

type PhysicalStockEntry struct {
	El                *XMLNode
	WarehouseID       string
	LocationID        string
	ProductCode       string
	StockAccountNo    string
	ProductType       string
	ProductStatus     string
	CommodityCode     string
	OwnerID           string
	UOM               string
	UnitPrice         float64
	OpenQty           float64
	OpenValue         float64
	CloseQty          float64
	CloseValue        float64
	StockChar         string
	StockCharValue    string
}

type OwnerEntry struct {
	El        *XMLNode
	CSEl      *XMLNode
	AddrEl    *XMLNode
	OwnerID   string
	RegNo     string
	Name      string
	City      string
	Country   string
	AccountID string
}

type AssetEntry struct {
	El               *XMLNode
	ValEl            *XMLNode
	AssetID          string
	AccountID        string
	Description      string
	SupplierID       string
	SupplierName     string
	AcquisitionDate  string
	StartUpDate      string
	ValuationType    string
	ValuationClass   string
	AcqCostBegin     float64
	AcqCostEnd       float64
	AssetLifeYear    string
	BookValueBegin   float64
	DepreciationMeth string
	DepreciationPer  float64
	AccumDepr        float64
	BookValueEnd     float64
}

type GeneralLedger struct {
	El              *XMLNode
	DeclaredEntries int
	DeclaredDebit   float64
	DeclaredCredit  float64
	CalcDebit       float64
	CalcCredit      float64
	Journals        []*Journal
	Transactions    []*Transaction
	Lines           []*GLLine
}

type Journal struct {
	El          *XMLNode
	ID          string
	Description string
	Type        string
	TxCount     int
	LineCount   int
	TotalDebit  float64
	TotalCredit float64
	Diff        float64
}

type Transaction struct {
	El          *XMLNode
	ID          string
	JournalID   string
	JournalDesc string
	Date        string
	GLDate      string
	Description string
	CustomerID  string
	SupplierID  string
	LineCount   int
	TotalDebit  float64
	TotalCredit float64
	Diff        float64
	IsBalanced  bool
	Lines       []*GLLine
}

type GLLine struct {
	El              *XMLNode
	Tx              *Transaction
	RecordID        string
	JournalID       string
	TransactionID   string
	TransactionDate string
	AccountID       string
	AccountDesc     string
	CustomerID      string
	SupplierID      string
	PartnerID       string
	PartnerName     string
	Description     string
	Debit           float64
	Credit          float64
	Currency        string
	TaxType         string
	TaxCode         string
	TaxAmount       float64
}

type SourceDocuments struct {
	SalesInvoices     InvoiceGroup
	PurchaseInvoices  InvoiceGroup
	Payments          PaymentGroup
	MovementOfGoods   MovementGroup
	AssetTransactions AssetTxGroup
}

type InvoiceGroup struct {
	El              *XMLNode
	Kind            string // "sales" or "purchase"
	DeclaredEntries int
	DeclaredDebit   float64
	DeclaredCredit  float64
	TotalNet        float64
	TotalTax        float64
	TotalGross      float64
	Invoices        []*Invoice
}

type Invoice struct {
	El          *XMLNode
	InfoEl      *XMLNode
	AddrEl      *XMLNode
	Kind        string
	InvoiceNo   string
	Date        string
	Type        string
	AccountID   string
	PartnerID   string
	PartnerName string
	City        string
	Country     string
	SelfBilling string
	Currency    string
	Net         float64
	Tax         float64
	Gross       float64
	LineCount   int
	Lines       []*InvoiceLine
}

type InvoiceLine struct {
	El           *XMLNode
	Inv          *Invoice
	LineNumber   string
	AccountID    string
	ProductCode  string
	Description  string
	Quantity     float64
	UnitPrice    float64
	Amount       float64
	SignedAmount float64
	Currency     string
	DC           string
	TaxType      string
	TaxCode      string
	TaxAmount    float64
	SignedTax    float64
	TaxPointDate string
}

type PaymentGroup struct {
	El              *XMLNode
	DeclaredEntries int
	DeclaredDebit   float64
	DeclaredCredit  float64
	TotalDebit      float64
	TotalCredit     float64
	Payments        []*Payment
}

type Payment struct {
	El          *XMLNode
	RefNo       string
	Date        string
	Method      string
	Mechanism   string
	Description string
	PartnerID   string
	PartnerName string
	Currency    string
	Debit       float64
	Credit      float64
	Amount      float64
	LineCount   int
	Lines       []*PaymentLine
}

type PaymentLine struct {
	El          *XMLNode
	Pay         *Payment
	LineNumber  string
	AccountID   string
	CustomerID  string
	SupplierID  string
	PartnerID   string
	PartnerName string
	DC          string
	Amount      float64
	Currency    string
}

type MovementGroup struct {
	El                  *XMLNode
	DeclaredLines       int
	TotalQtyReceived    float64
	TotalQtyIssued      float64
	Movements           []*StockMovement
}

type StockMovement struct {
	El            *XMLNode
	Reference     string
	Date          string
	PostingDate   string
	MovementType  string
	SourceID      string
	SystemID      string
	LineCount     int
	TotalQty      float64
	TotalValue    float64
	Lines         []*StockMovementLine
}

type StockMovementLine struct {
	El              *XMLNode
	Mov             *StockMovement
	LineNumber      string
	AccountID       string
	TransactionID   string
	ProductCode     string
	StockAccountNo  string
	Quantity        float64
	UOM             string
	BookValue       float64
	MovementSubType string
	Comments        string
}

type AssetTxGroup struct {
	El              *XMLNode
	DeclaredEntries int
	TotalAmount     float64
	Transactions    []*AssetTransaction
}

type AssetTransaction struct {
	El              *XMLNode
	ValEl           *XMLNode
	TxID            string
	AssetID         string
	TxType          string
	Description     string
	TxDate          string
	TransactionID   string
	SupplierID      string
	SupplierName    string
	ValuationType   string
	AcqCostOnTx     float64
	BookValueOnTx   float64
	TxAmount        float64
}

type AuditCheck struct {
	Status     string // "ok", "warn", "error"
	Title      string
	Desc       string
	ActionText string
	ActionView string
	FilterKey  string
	FilterVal  string
}

type TrialBalanceSummary struct {
	OpenD     float64
	OpenC     float64
	CloseD    float64
	CloseC    float64
	DiffOpen  float64
	DiffClose float64
}

type AuditReport struct {
	Checks       []AuditCheck
	IssueCount   int
	TrialBalance TrialBalanceSummary
}
