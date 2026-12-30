package ui

import (
	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/container"
	"fyne.io/fyne/v2/dialog"
	"fyne.io/fyne/v2/widget"
)

const legalTermsText = `TERMENI ȘI CONDIȚII DE UTILIZARE — FacturaFlow D406-Viewer

1. SCOPUL EXCLUSIV AL PROGRAMULUI
Acest program trebuie utilizat exclusiv în scopuri de vizualizare, testare, diagnosticare și soluționare a problemelor care apar la validarea și transmiterea declarației informative D406 (SAF-T), în special atunci când DUKIntegrator afișează multiple erori care nu par să aibă sens.

2. O DECLARAȚIE MODIFICATĂ NU ESTE O SOLUȚIE COMPLETĂ ȘI NU ESTE RECOMANDATĂ
O declarație D406 (XML) modificată de acest program NU este o soluție completă și NU este recomandată pentru depunerea finală. Corecțiile definitive trebuie efectuate întotdeauna în aplicația sursă de contabilitate / ERP, urmată de regenerarea declarației D406.

3. EXONERARE TOTALĂ DE RĂSPUNDERE
Dezvoltatorul softului nu își asumă absolut niciun fel de răspundere (fiscală, contabilă, juridică sau financiară) pentru fișierele XML editate de program, pentru eventuale amenzi, penalități, respingeri DUKIntegrator/ANAF sau pierderi de date. Utilizatorul poartă întreaga responsabilitate pentru copiile de siguranță (backup), validarea și depunerea declarațiilor.

4. LICENȚĂ — UTILIZARE COMERCIALĂ FĂRĂ VÂNZARE
Programul poate fi utilizat gratuit atât în scop personal, cât și într-un spațiu comercial (uz intern de către firme, cabinete de contabilitate etc.). Vânzarea, revânzarea, închirierea sau comercializarea acestui program către terți este strict interzisă fără acordul scris al autorului. Programul este oferit „CA ATARE” („AS IS”), fără nicio garanție.`

func (a *App) showLegalDialog() {
	lbl := widget.NewLabel(legalTermsText)
	lbl.Wrapping = fyne.TextWrapWord
	dlg := dialog.NewCustom(
		"Termeni și Condiții · Licență (Uz Comercial, Fără Vânzare)",
		"Am înțeles",
		container.NewVScroll(lbl),
		a.win,
	)
	dlg.Resize(fyne.NewSize(660, 480))
	dlg.Show()
}
