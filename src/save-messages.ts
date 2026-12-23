/** How saving a file ended. The last three are `SaveError` (src-tauri/src/save_file/mod.rs). */
export type SaveResult = 'saved' | 'cancelled' | 'full' | 'refused' | 'failed';

const en: Record<SaveResult, string> = {
  saved: 'File saved.',
  cancelled: 'Cancelled: no file was saved.',
  full: 'Not saved: the disk is full.',
  refused: 'Not saved: the system refused to write there.',
  failed: 'The file could not be saved.',
};

/** In the languages of the web app (app/ui, lib/i18n). */
const messages: Record<string, Record<SaveResult, string>> = {
  en,
  de: {
    saved: 'Datei gespeichert.',
    cancelled: 'Abgebrochen: Es wurde keine Datei gespeichert.',
    full: 'Nicht gespeichert: Der Speicher ist voll.',
    refused: 'Nicht gespeichert: Das System hat das Schreiben dort verweigert.',
    failed: 'Die Datei konnte nicht gespeichert werden.',
  },
  es: {
    saved: 'Archivo guardado.',
    cancelled: 'Cancelado: no se ha guardado ningún archivo.',
    full: 'No se ha guardado: el disco está lleno.',
    refused: 'No se ha guardado: el sistema no permite escribir ahí.',
    failed: 'No se ha podido guardar el archivo.',
  },
  fr: {
    saved: 'Fichier enregistré.',
    cancelled: 'Annulé : aucun fichier n’a été enregistré.',
    full: 'Non enregistré : le disque est plein.',
    refused: 'Non enregistré : le système a refusé d’écrire à cet endroit.',
    failed: 'Le fichier n’a pas pu être enregistré.',
  },
  it: {
    saved: 'File salvato.',
    cancelled: 'Annullato: nessun file è stato salvato.',
    full: 'Non salvato: il disco è pieno.',
    refused: 'Non salvato: il sistema non permette di scrivere lì.',
    failed: 'Impossibile salvare il file.',
  },
  nl: {
    saved: 'Bestand opgeslagen.',
    cancelled: 'Geannuleerd: er is geen bestand opgeslagen.',
    full: 'Niet opgeslagen: de schijf is vol.',
    refused: 'Niet opgeslagen: het systeem weigerde daar te schrijven.',
    failed: 'Het bestand kon niet worden opgeslagen.',
  },
  nb: {
    saved: 'Filen er lagret.',
    cancelled: 'Avbrutt: ingen fil ble lagret.',
    full: 'Ikke lagret: disken er full.',
    refused: 'Ikke lagret: systemet nektet å skrive der.',
    failed: 'Filen kunne ikke lagres.',
  },
  nn: {
    saved: 'Fila er lagra.',
    cancelled: 'Avbroten: inga fil vart lagra.',
    full: 'Ikkje lagra: disken er full.',
    refused: 'Ikkje lagra: systemet nekta å skrive der.',
    failed: 'Fila kunne ikkje lagrast.',
  },
};

/** In the language the web app shows, which it names on the page. */
export function saveMessage(result: SaveResult): string {
  return (messages[document.documentElement.lang] ?? en)[result];
}
