use gpui::{rgb, Hsla};

pub const XML_SUPPORT_DATE: &str = "16.02.2026";
pub const XML_SCHEMA_VERSION: &str = "4.1.16";

pub const EDIT_DISCLAIMER: &str = "Notă importantă: Modificarea directă a fișierului XML nu reprezintă soluția completă de corecție contabilă și nu este recomandată pentru depunere finală. Aceasta permite doar testarea unor modificări mici, punctuale, atunci când DUKIntegrator prezintă multiple erori care nu par să aibă sens. Corecțiile definitive trebuie efectuate în aplicația sursă de contabilitate / ERP.";

pub const LEGAL_TERMS_TEXT: &str = "\
TERMENI ȘI CONDIȚII DE UTILIZARE — FacturaFlow D406-Viewer

1. SCOPUL EXCLUSIV AL PROGRAMULUI
Acest program trebuie utilizat exclusiv în scopuri de vizualizare, testare, diagnosticare și soluționare a problemelor care apar la validarea și transmiterea declarației informative D406 (SAF-T), în special atunci când DUKIntegrator afișează multiple erori care nu par să aibă sens.

2. O DECLARAȚIE MODIFICATĂ NU ESTE O SOLUȚIE COMPLETĂ ȘI NU ESTE RECOMANDATĂ
O declarație D406 (XML) modificată de acest program NU este o soluție completă și NU este recomandată pentru depunerea finală către ANAF. Corecțiile definitive trebuie efectuate întotdeauna în aplicația sursă de contabilitate / ERP, urmată de regenerarea declarației D406.

3. EXONERARE TOTALĂ DE RĂSPUNDERE
Dezvoltatorul softului nu își asumă absolut niciun fel de răspundere (fiscală, contabilă, juridică sau financiară) pentru fișierele XML editate de program, pentru eventuale amenzi, penalități, respingeri DUKIntegrator/ANAF sau pierderi de date. Utilizatorul poartă întreaga responsabilitate pentru copiile de siguranță (backup), validarea și depunerea declarațiilor.

4. LICENȚĂ — UTILIZARE COMERCIALĂ FĂRĂ VÂNZARE
Programul poate fi utilizat gratuit atât în scop personal, cât și într-un spațiu comercial (uz intern de către firme, cabinete de contabilitate etc.). Vânzarea, revânzarea, închirierea sau comercializarea acestui program către terți este strict interzisă fără acordul scris al autorului. Programul este oferit „CA ATARE” („AS IS”), fără nicio garanție.";

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface_2: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub primary: Hsla,
    pub primary_soft: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warn: Hsla,
    pub warn_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub white: Hsla,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            bg: rgb(0xf5f7fb).into(),
            surface: gpui::hsla(0.0, 0.0, 1.0, 0.94),
            surface_2: gpui::hsla(220.0 / 360.0, 0.35, 0.96, 0.94),
            border: rgb(0xe2e8f0).into(),
            border_strong: rgb(0xcbd5e1).into(),
            text: rgb(0x0f172a).into(),
            text_muted: rgb(0x64748b).into(),
            primary: rgb(0x2563eb).into(),
            primary_soft: rgb(0xeff6ff).into(),
            success: rgb(0x059669).into(),
            success_soft: rgb(0xecfdf5).into(),
            warn: rgb(0xd97706).into(),
            warn_soft: rgb(0xfffbeb).into(),
            danger: rgb(0xdc2626).into(),
            danger_soft: rgb(0xfef2f2).into(),
            white: rgb(0xffffff).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: rgb(0x0c1424).into(),
            surface: gpui::hsla(220.0 / 360.0, 0.45, 0.11, 0.92),
            surface_2: gpui::hsla(217.0 / 360.0, 0.35, 0.16, 0.92),
            border: rgb(0x1c2a45).into(),
            border_strong: rgb(0x2c3f63).into(),
            text: rgb(0xf1f5f9).into(),
            text_muted: rgb(0x94a3b8).into(),
            primary: rgb(0x3b82f6).into(),
            primary_soft: rgb(0x172554).into(),
            success: rgb(0x10b981).into(),
            success_soft: rgb(0x064e3b).into(),
            warn: rgb(0xf59e0b).into(),
            warn_soft: rgb(0x451a03).into(),
            danger: rgb(0xef4444).into(),
            danger_soft: rgb(0x450a0a).into(),
            white: rgb(0xffffff).into(),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}
