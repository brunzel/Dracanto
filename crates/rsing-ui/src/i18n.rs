//! Built-in UI messages. Every row of `MESSAGES` holds the first five languages;
//! the array length enforces complete rows at compile time. Each further language
//! has a file in `locales/`, paired with it in `ADDITIONAL`; a test checks that it
//! has every key. English source messages are stable lookup keys. Only authored UI
//! text is translated: never pass names, song metadata, lyrics, or device names
//! to `tr`.
use rsing_library::Language;
use std::{cell::Cell, collections::HashMap, sync::OnceLock};
thread_local! { static ACTIVE: Cell<Language> = const { Cell::new(Language::English) }; }
/// Activate on the UI thread at startup and when the saved setting changes.
pub fn set_language(language: Language) {
    ACTIVE.set(language);
    rsing_render::text::set_text_language(language.code());
}
/// Return the language active on the current UI thread.
pub fn language() -> Language {
    ACTIVE.get()
}
/// Borrow a built-in translation, falling back to the source for unknown keys.
pub fn tr(source: &str) -> &str {
    translate(ACTIVE.get(), source)
}
pub fn translate(language: Language, source: &str) -> &str {
    static INDEX: OnceLock<HashMap<&'static str, [&'static str; Language::ALL.len()]>> =
        OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let mut index: HashMap<_, _> = MESSAGES
            .iter()
            .map(|row| {
                let mut values = [""; Language::ALL.len()];
                values[..5].copy_from_slice(row);
                (row[0], values)
            })
            .collect();
        for (language, catalog) in ADDITIONAL {
            for (key, value) in *catalog {
                index.get_mut(key).expect("known catalog key")[*language as usize] = value;
            }
        }
        index
    });
    index
        .get(source)
        .map_or(source, |row| row[language as usize])
}
/// Replace named arguments in one pass, without interpreting argument contents.
pub fn message(source: &str, args: &[(&str, String)]) -> String {
    let mut rest = tr(source);
    let mut out = String::new();
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}').map(|i| start + i) else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &rest[start + 1..end];
        if let Some((_, value)) = args.iter().find(|(key, _)| *key == name) {
            out.push_str(value);
        } else {
            out.push_str(&rest[start..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}
/// Two translated sentences behind each other. After a full stop of Chinese and
/// Japanese there is no space, because it is as wide as a letter.
pub fn sentences(first: &str, second: &str) -> String {
    let space = if first.ends_with('。') { "" } else { " " };
    format!("{first}{space}{second}")
}
pub fn numbered(source: &str, n: usize) -> String {
    message(source, &[("n", n.to_string())])
}
/// A number of things: one has a text of its own.
pub fn counted(one: &'static str, many: &str, n: usize) -> String {
    match n {
        1 => tr(one).into(),
        n => numbered(many, n),
    }
}
const MESSAGES: &[[&str; 5]] = &[
    ["Damaged settings were reset. A backup was kept.", "Beschädigte Einstellungen wurden zurückgesetzt. Eine Sicherung bleibt erhalten.", "Se restablecieron los ajustes dañados. Se guardó una copia.", "Les réglages endommagés ont été réinitialisés. Une copie a été conservée.", "Impostazioni danneggiate ripristinate. È stata conservata una copia."],
    ["The settings could not be saved.", "Die Einstellungen konnten nicht gespeichert werden.", "No se pudieron guardar los ajustes.", "Les réglages n’ont pas pu être enregistrés.", "Impossibile salvare le impostazioni."],
    ["A result could not be saved.", "Ein Ergebnis konnte nicht gespeichert werden.", "No se pudo guardar un resultado.", "Un résultat n’a pas pu être enregistré.", "Impossibile salvare un risultato."],
    ["Skip", "Überspringen", "Saltar", "Passer", "Salta"],
    ["Noise gate", "Rauschschwelle", "Umbral de ruido", "Seuil de bruit", "Soglia rumore"],
    ["Mic delay", "Mikrofonverzögerung", "Retardo del micro", "Retard du micro", "Ritardo microfono"],
    ["Sounds below the mark count as silence. Raise it if music from the loudspeakers scores points, lower it if quiet singing is not recognized.", "Was leiser ist als die Marke, gilt als Stille. Erhöhe den Wert, wenn Musik aus den Lautsprechern Punkte bringt. Senke ihn, wenn leises Singen nicht erkannt wird.", "Lo que suene más bajo que la marca cuenta como silencio. Aumenta el valor si la música de los altavoces da puntos y redúcelo si no se reconoce tu voz cuando cantas bajito.", "Les sons plus faibles que le repère comptent comme du silence. Augmente la valeur si la musique des haut-parleurs rapporte des points, baisse-la si le chant à voix basse n’est pas reconnu.", "Ciò che è più debole del segno conta come silenzio. Aumenta il valore se la musica degli altoparlanti dà punti, riducilo se il canto a bassa voce non viene riconosciuto."],
    ["Every voice reaches the game a little late, over Bluetooth even more. Raise this if your voice appears too late on the notes, lower it if it appears too early.", "Jede Stimme kommt etwas verspätet im Spiel an, über Bluetooth noch später. Erhöhe den Wert, wenn deine Stimme zu spät auf den Noten erscheint. Senke ihn, wenn sie zu früh erscheint.", "La voz siempre llega al juego un poco tarde, y por Bluetooth aún más. Aumenta el valor si tu voz aparece demasiado tarde sobre las notas y redúcelo si aparece demasiado pronto.", "La voix arrive toujours dans le jeu avec un peu de retard, encore plus en Bluetooth. Augmente la valeur si ta voix apparaît trop tard sur les notes, baisse-la si elle apparaît trop tôt.", "La voce arriva sempre al gioco con un po’ di ritardo, ancora di più via Bluetooth. Aumenta il valore se la tua voce appare troppo tardi sulle note, riducilo se appare troppo presto."],
    ["Perfect line!", "Perfekte Zeile!", "¡Frase perfecta!", "Phrase parfaite !", "Frase perfetta!"],
    ["Great!", "Super!", "¡Genial!", "Super !", "Fantastico!"],
    ["Good!", "Gut!", "¡Bien!", "Bien !", "Bene!"],
    ["Notes", "Noten", "Notas", "Notes", "Note"],
    ["Golden notes", "Goldene Noten", "Notas doradas", "Notes dorées", "Note dorate"],
    ["Line bonus", "Zeilenbonus", "Bono de frase", "Bonus de phrase", "Bonus frase"],
    ["New record!", "Neuer Rekord!", "¡Nuevo récord!", "Nouveau record !", "Nuovo record!"],
    ["This song can't be played. Choose another song.", "Dieser Song kann nicht gespielt werden. Wähle einen anderen Song.", "Esta canción no se puede reproducir. Elige otra canción.", "Cette chanson ne peut pas être lue. Choisis-en une autre.", "Questa canzone non può essere riprodotta. Scegline un'altra."],
    ["This song can't be played. Draw another one without a joker.", "Dieser Song kann nicht gespielt werden. Ziehe ohne Joker einen neuen.", "Esta canción no se puede reproducir. Sortea otra sin gastar comodín.", "Cette chanson ne peut pas être lue. Tires-en une autre sans joker.", "Questa canzone non può essere riprodotta. Sorteggiane un'altra senza jolly."],
    ["Nicely sung!", "Schön gesungen!", "¡Bien cantado!", "Bien chanté !", "Ben cantato!"],
    ["There is more in you!", "Da geht noch mehr!", "¡Puedes dar más!", "Tu peux faire mieux !", "Puoi dare di più!"],
    ["The stage is still waiting for you.", "Die Bühne wartet noch auf dich.", "El escenario aún te espera.", "La scène t’attend encore.", "Il palco ti aspetta ancora."],
    ["Canti believes in you!", "Canti glaubt an dich!", "¡Canti cree en ti!", "Canti croit en toi !", "Canti crede in te!"],
    ["You all made it shine.", "Ihr habt die Bühne gerockt.", "Habéis brillado.", "Vous avez brillé.", "Avete brillato."],
    ["Nicely sung, everyone!", "Das habt ihr schön gesungen!", "¡Habéis cantado bien!", "Vous avez bien chanté !", "Avete cantato bene!"],
    ["Together you can do even more!", "Zusammen geht noch mehr!", "¡Juntos podéis dar más!", "Ensemble, vous pouvez faire mieux !", "Insieme potete dare di più!"],
    ["The stage is still waiting for you all.", "Die Bühne wartet noch auf euch.", "El escenario aún os espera.", "La scène vous attend encore.", "Il palco vi aspetta ancora."],
    ["Canti cheers you all on!", "Canti jubelt euch zu!", "¡Canti os anima!", "Canti vous encourage tous !", "Canti fa il tifo per voi!"],
    ["Canti believes in you all!", "Canti glaubt an euch!", "¡Canti cree en vosotros!", "Canti croit en vous !", "Canti crede in voi!"],
    ["Silence can be art, too.", "Stille kann ja auch Kunst sein.", "El silencio también es un arte.", "Le silence aussi est un art.", "Anche il silenzio è un’arte."],
    ["Perfect harmony, in total silence.", "Perfekte Harmonie – beim Schweigen.", "Armonía perfecta… en silencio.", "Harmonie parfaite… en silence.", "Armonia perfetta… in silenzio."],
    ["Canti is still waiting for the first note.", "Canti wartet noch auf den ersten Ton.", "Canti aún espera la primera nota.", "Canti attend encore la première note.", "Canti aspetta ancora la prima nota."],
    ["Microphone not working", "Mikrofon funktioniert nicht", "El micrófono no funciona", "Le micro ne fonctionne pas", "Il microfono non funziona"],
    ["Microphone is muted", "Mikrofon ist stumm", "Micrófono silenciado", "Micro coupé", "Microfono silenziato"],
    ["Only silence arrives. Check the mute switch on the microphone, and the input volume and microphone permission in the system settings.", "Es kommt nur Stille an. Prüfe den Stummschalter am Mikrofon und in den Systemeinstellungen die Eingangslautstärke und den Mikrofonzugriff.", "Solo llega silencio. Revisa el botón de silencio del micrófono y, en los ajustes del sistema, el volumen de entrada y el acceso al micrófono.", "Le jeu ne reçoit que du silence. Vérifie le bouton de sourdine du micro et, dans les réglages du système, le volume d’entrée et l’accès au micro.", "Arriva solo silenzio. Controlla il tasto muto del microfono e, nelle impostazioni di sistema, il volume di ingresso e l’accesso al microfono."],
    ["This song's audio can't be played. Choose another song.", "Der Ton dieses Songs lässt sich nicht abspielen. Wähle einen anderen Song.", "No se puede reproducir el audio. Elige otra canción.", "Impossible de lire l’audio. Choisis une autre chanson.", "Impossibile riprodurre l’audio. Scegli un altro brano."],
    ["Motion", "Bewegung", "Movimiento", "Mouvement", "Movimento"],
    ["Reduced", "Reduziert", "Reducido", "Réduit", "Ridotto"],
    ["Normal", "Normal", "Normal", "Normal", "Normale"],
    ["Vivid", "Lebhaft", "Intenso", "Vif", "Vivace"],
    ["Beat bob", "Taktwippen", "Al ritmo", "En rythme", "A ritmo"],
    ["Count in", "Einzählen", "Dar entrada", "Départ", "Contare"],
    ["Joy jump", "Freudensprung", "Salto de alegría", "Saut de joie", "Salto di gioia"],
    ["Bow", "Verbeugung", "Reverencia", "Révérence", "Inchino"],
    ["Encourage", "Aufmuntern", "Animar", "Encourager", "Incoraggiare"],
    ["Peek and wave", "Lugen & winken", "Mirar y saludar", "Coucou", "Cucù e saluto"],
    ["Stumble", "Stolpern", "Tropezar", "Trébucher", "Inciampare"],
    ["Sneeze", "Niesen", "Estornudar", "Éternuer", "Starnutire"],
    ["Chase spark", "Funkenjagd", "Cazar chispa", "Chasse étincelle", "Caccia scintilla"],
    ["Sleep", "Schlafen", "Dormir", "Dormir", "Dormire"],
    ["Wake up", "Aufwachen", "Despertar", "Se réveiller", "Svegliarsi"],
    ["Air guitar", "Luftgitarre", "Guitarra aérea", "Air guitare", "Chitarra immaginaria"],
    ["Victory lap", "Ehrenrunde", "Vuelta de honor", "Tour d’honneur", "Giro d’onore"],
    ["Canti brings the fire. You bring the voice.", "Canti bringt das Feuer. Du die Stimme.", "Canti pone el fuego. Tú, la voz.", "Canti apporte le feu. Toi, la voix.", "Canti porta il fuoco. Tu, la voce."],
    ["Canti is ready. Are you?", "Canti ist bereit. Du auch?", "Canti está listo. ¿Y tú?", "Canti est prêt. Et toi ?", "Canti è pronto. E tu?"],
    ["Program, texts and pictures made with AI", "Programm, Texte und Bilder mit KI erstellt", "Programa, textos e imágenes creados con IA", "Programme, textes et images créés avec l’IA", "Programma, testi e immagini creati con l’IA"],
    ["Canti cheers you on!", "Canti jubelt dir zu!", "¡Canti te anima!", "Canti t’encourage !", "Canti fa il tifo per te!"],
    ["Free choice", "Freie Wahl", "Libre elección", "Choix libre", "Scelta libera"],
    ["Your songs. Your medley.", "Deine Songs. Dein Medley.", "Tus canciones. Tu medley.", "Tes chansons. Ton medley.", "I tuoi brani. Il tuo medley."],
    ["Random medleys", "Zufällige Medleys", "Medleys aleatorios", "Medleys aléatoires", "Medley casuali"],
    ["Let the music surprise you", "Lass dich überraschen", "Déjate sorprender", "Laisse-toi surprendre", "Lasciati sorprendere"],
    ["Enter adds the selected song", "Enter reiht den Song ein", "Intro añade la canción", "Entrée ajoute la chanson", "Invio aggiunge il brano"],
    ["Choose songs for your medley", "Wähle Songs für dein Medley", "Elige canciones para tu medley", "Choisis tes chansons", "Scegli i brani per il medley"],
    ["Queue full · select an entry to remove", "Liste voll · Eintrag zum Entfernen wählen", "Lista llena · elige un tema para quitar", "Liste pleine · choisir un titre à retirer", "Lista piena · scegli un brano da rimuovere"],
    ["Select an entry to remove it", "Eintrag zum Entfernen auswählen", "Selecciona un tema para quitarlo", "Choisir un titre pour le retirer", "Seleziona un brano per rimuoverlo"],
    ["Sing now", "Jetzt lossingen", "Cantar ahora", "Chanter maintenant", "Canta ora"],
    ["F9: sing now", "F9: jetzt lossingen", "F9: cantar", "F9 : chanter", "F9: canta"],

    ["Auto medley: {duration}", "Automatisches Medley: {duration}", "Medley automático: {duration}", "Medley automatique : {duration}", "Medley automatico: {duration}"],
    ["Tagged medley: {duration}", "Medley aus Tags: {duration}", "Medley definido: {duration}", "Medley défini : {duration}", "Medley definito: {duration}"],
    ["Loading medley…", "Medley wird geladen…", "Cargando medley…", "Chargement du medley…", "Caricamento medley…"],
    ["Enter add to queue", "Enter einreihen", "Intro añadir a cola", "Entrée ajouter", "Invio aggiungi"],
    ["Medley round · Songs: {n} · average score", "Medley-Runde · Songs: {n} · Durchschnitt", "Ronda medley · {n} canciones · promedio", "Manche medley · {n} chansons · moyenne", "Turno medley · {n} brani · media"],
    ["Medley", "Medley", "Medley", "Medley", "Medley"],
    ["Clear queue", "Warteschlange leeren", "Vaciar cola", "Vider la sélection", "Svuota coda"],
    ["Medley scores are shown for this round only", "Medley-Wertungen gelten nur für diese Runde", "Las puntuaciones de medley son solo para esta ronda", "Les scores du medley concernent cette manche uniquement", "I punteggi medley valgono solo per questo turno"],
    ["No suitable medley songs found", "Keine geeigneten Medley-Songs gefunden", "No hay canciones aptas para medley", "Aucune chanson adaptée au medley", "Nessun brano adatto al medley"],
    ["Medley unavailable. Choose another song or retry.", "Medley nicht verfügbar. Anderen Song wählen oder erneut versuchen.", "Medley no disponible. Elige otra canción o reintenta.", "Medley indisponible. Choisis une autre chanson ou réessaie.", "Medley non disponibile. Scegli un altro brano o riprova."],

    ["Tab / arrows: select · Enter: activate · Esc / right-click: settings", "Tab / Pfeile: Auswahl · Enter: aktivieren · Esc / Rechtsklick: Einstellungen", "Tab / flechas: seleccionar · Intro: activar · Esc / clic derecho: ajustes", "Tab / flèches : choisir · Entrée : activer · Échap / clic droit : paramètres", "Tab / frecce: seleziona · Invio: attiva · Esc / clic destro: impostazioni"],
    ["Loading model…", "Modell wird geladen…", "Cargando modelo…", "Chargement du modèle…", "Caricamento modello…"],
    ["Model could not be loaded", "Modell konnte nicht geladen werden", "No se pudo cargar el modelo", "Impossible de charger le modèle", "Impossibile caricare il modello"],
    ["Reset view", "Ansicht zurücksetzen", "Restablecer vista", "Réinitialiser la vue", "Ripristina vista"],
    ["Zoom out", "Verkleinern", "Alejar", "Éloigner", "Allontana"],
    ["Zoom in", "Vergrößern", "Acercar", "Rapprocher", "Avvicina"],
    ["Orbit right", "Ansicht rechts", "Girar derecha", "Tourner à droite", "Ruota a destra"],
    ["Orbit left", "Ansicht links", "Girar izquierda", "Tourner à gauche", "Ruota a sinistra"],
    ["Restart", "Neustart", "Reiniciar", "Recommencer", "Ricomincia"],
    ["Fire", "Feuer speien", "Escupir fuego", "Cracher du feu", "Sputa fuoco"],
    ["Fly", "Fliegen", "Volar", "Voler", "Vola"],
    ["Walk", "Laufen", "Caminar", "Marcher", "Cammina"],
    ["Idle", "Ruhe", "Reposo", "Repos", "Riposo"],
    ["Meet Canti", "Lerne Canti kennen", "Conoce a Canti", "Rencontre Canti", "Conosci Canti"],
    ["Delete profile", "Profil löschen", "Eliminar perfil", "Supprimer le profil", "Elimina profilo"],
    ["Delete profile?", "Profil löschen?", "¿Eliminar perfil?", "Supprimer le profil ?", "Eliminare il profilo?"],
    ["The profile disappears from player selection. All statistics are kept.", "Das Profil verschwindet aus der Spielerauswahl. Alle Statistiken bleiben erhalten.", "El perfil desaparece de la selección. Se conservan todas las estadísticas.", "Le profil disparaît de la sélection. Toutes les statistiques sont conservées.", "Il profilo scompare dalla selezione. Tutte le statistiche restano."],
    ["Choose a profile to delete. Statistics are kept.", "Wähle ein Profil zum Löschen. Die Statistiken bleiben erhalten.", "Elige un perfil para eliminar. Las estadísticas se conservan.", "Choisis un profil à supprimer. Les statistiques restent.", "Scegli un profilo da eliminare. Le statistiche restano."],
    ["Done", "Fertig", "Listo", "Terminé", "Fatto"],

    ["Personal score overview", "Persönliche Bestleistungen", "Puntuaciones personales", "Scores personnels", "Punteggi personali"],
    ["{songs} voices on stage · {parties} Challenges completed", "{songs} Gesangsauftritte · {parties} Challenges abgeschlossen", "{songs} actuaciones · {parties} Challenges completados", "{songs} prestations · {parties} Challenges terminés", "{songs} esibizioni · {parties} Challenge completati"],
    ["Voices on stage: {songs} · Challenges completed: {parties}", "Gesangsauftritte: {songs} · Abgeschlossene Challenges: {parties}", "Actuaciones: {songs} · Challenges completados: {parties}", "Prestations : {songs} · Challenges terminés : {parties}", "Esibizioni: {songs} · Challenge completati: {parties}"],
    ["Song records", "Songrekorde", "Récords por canción", "Records par chanson", "Record per brano"],
    ["Singing stars", "Aktivste Spieler", "Estrellas del canto", "Nos voix stars", "Stelle del canto"],
    ["History", "Verlauf", "Historial", "Historique", "Cronologia"],
    ["Your voices. Your songs. Your best moments.", "Eure Stimmen. Eure Songs. Eure schönsten Momente.", "Vuestras voces. Vuestras canciones. Vuestros mejores momentos.", "Vos voix. Vos chansons. Vos meilleurs moments.", "Le vostre voci. Le vostre canzoni. I vostri momenti più belli."],
    ["One song, one record. Who set the bar?", "Ein Song, ein Rekord. Wer hat ihn aufgestellt?", "Una canción, un récord. ¿Quién lo consiguió?", "Une chanson, un record. Qui a placé la barre ?", "Una canzone, un record. Chi lo ha stabilito?"],
    ["Personal bests by difficulty. Every voice can shine.", "Persönliche Bestleistungen je Schwierigkeit. Jede Stimme zählt.", "Mejores marcas por dificultad. Cada voz puede brillar.", "Records personnels par difficulté. Chaque voix peut briller.", "Record personali per difficoltà. Ogni voce può brillare."],
    ["The songs you keep coming back to.", "Diese Songs gehen immer.", "Las canciones que siempre queréis repetir.", "Les chansons que vous aimez retrouver.", "Le canzoni che amate ricantare."],
    ["Every song counts. Meet your most active singers.", "Jeder Song zählt. Wer singt am häufigsten?", "Cada canción cuenta. ¿Quién canta más?", "Chaque chanson compte. Qui chante le plus ?", "Ogni canzone conta. Chi canta di più?"],
    ["Great rounds. Shared victories.", "Starke Runden. Gemeinsame Siege.", "Grandes rondas. Victorias compartidas.", "De belles manches. Des victoires partagées.", "Grandi sfide. Vittorie condivise."],
    ["Every session has a story. Find yours here.", "Jede Runde hat ihre Geschichte. Hier findet ihr eure.", "Cada sesión tiene su historia. Encuentra la tuya.", "Chaque session a son histoire. Retrouvez la vôtre.", "Ogni sessione ha una storia. Ritrova la tua."],
    ["Search songs or singers", "Song oder Name suchen", "Buscar canción o cantante", "Chercher une chanson ou une voix", "Cerca canzone o cantante"],
    ["Hide filters", "Filter zuklappen", "Ocultar filtros", "Masquer les filtres", "Nascondi filtri"],
    ["Filters", "Filter", "Filtros", "Filtres", "Filtri"],
    ["Reset filters", "Filter zurücksetzen", "Restablecer filtros", "Réinitialiser les filtres", "Azzera filtri"],
    ["Selected player", "Spieler gefiltert", "Jugador seleccionado", "Joueur sélectionné", "Giocatore selezionato"],
    ["Explore your singing history", "Eure letzten Gesangsmomente ansehen", "Ver vuestro historial de canto", "Retrouver vos moments de chant", "Rivedi i vostri momenti di canto"],
    ["Most sung song", "Dauerbrenner", "La más cantada", "La favorite", "La più cantata"],
    ["Most active singer", "Mikrofonheld", "La voz más activa", "La voix la plus active", "La voce più attiva"],
    ["Highest score", "Punkterekord", "Mayor puntuación", "Meilleur score", "Punteggio più alto"],
    ["Completed songs", "Songs gesungen", "Canciones completas", "Chansons chantées", "Canzoni cantate"],
    ["Your next song starts the story.", "Euer nächster Song macht den Anfang.", "Vuestra próxima canción inicia la historia.", "Votre prochaine chanson ouvre le bal.", "La prossima canzone dà inizio alla storia."],
    ["Discover favorite songs", "Alle Lieblingssongs ansehen", "Ver las canciones favoritas", "Voir les chansons favorites", "Scopri le canzoni preferite"],
    ["Meet your singing stars", "Aktivste Spieler ansehen", "Ver las estrellas del canto", "Voir les voix stars", "Scopri le stelle del canto"],
    ["Explore song records", "Alle Songrekorde ansehen", "Ver los récords por canción", "Voir les records par chanson", "Scopri i record per brano"],
    ["Completed songs count here. Unfinished sessions stay in History.", "Hier zählen fertig gesungene Songs. Unbeendete Runden findet ihr im Verlauf.", "Aquí cuentan las canciones completas. Las sesiones sin terminar están en el historial.", "Les chansons terminées comptent ici. Les sessions inachevées restent dans l’historique.", "Qui contano le canzoni completate. Le sessioni interrotte restano nella cronologia."],
    ["{n} results", "{n} Ergebnisse", "{n} resultados", "{n} résultats", "{n} risultati"],
    ["No matches yet. Try resetting your filters.", "Keine Treffer. Setzt die Filter zurück und schaut noch mal.", "Sin resultados. Prueba a restablecer los filtros.", "Aucun résultat. Essayez de réinitialiser les filtres.", "Nessun risultato. Prova ad azzerare i filtri."],

    ["Arrows / Tab: choose · Enter: select · Esc: standings", "Pfeile / Tab: wählen · Enter: los · Esc: Rangliste", "Flechas / Tab: elegir · Intro: seleccionar · Esc: clasificación", "Flèches / Tab : choisir · Entrée : valider · Échap : classement", "Frecce / Tab: scegli · Invio: conferma · Esc: classifica"],
    ["Left/Right: category · Up/Down: choose · Enter: done", "←/→: Kategorie · ↑/↓: wählen · Enter: fertig", "←/→: categoría · ↑/↓: elegir · Intro: listo", "←/→ : catégorie · ↑/↓ : choisir · Entrée : terminer", "←/→: categoria · ↑/↓: scegli · Invio: fine"],
    ["Back to the song", "Zurück zum Song", "Volver a la canción", "Retour à la chanson", "Torna alla canzone"],
    ["The stage is waiting for you.", "Die Bühne wartet auf euch.", "El escenario os espera.", "La scène vous attend.", "Il palco vi aspetta."],
    ["The spotlight so far", "So steht’s bei euch", "Así va el espectáculo", "Où en est le spectacle ?", "Come sta andando?"],
    ["What a show!", "Was für ein Auftritt!", "¡Qué espectáculo!", "Quel spectacle !", "Che spettacolo!"],
    ["Let's sing!", "Jetzt singen!", "¡A cantar!", "Chantons !", "Cantiamo!"],
    ["Another song · 1 joker", "Anderer Song · 1 Joker", "Otra canción · 1 comodín", "Autre chanson · 1 joker", "Altra canzone · 1 jolly"],
    ["Jokers", "Joker", "Comodines", "Jokers", "Jolly"],
    ["{name} picks the song", "{name} wählt den Song", "{name} elige la canción", "{name} choisit la chanson", "{name} sceglie la canzone"],
    ["Choose a category, then draw your song.", "Kategorie wählen, Song ziehen und los!", "Elige una categoría y sortea una canción.", "Choisis une catégorie, puis tire une chanson.", "Scegli una categoria, poi estrai una canzone."],
    ["Your next song is a surprise.", "Lasst euch überraschen!", "La próxima canción es una sorpresa.", "Votre prochaine chanson est une surprise.", "La prossima canzone è una sorpresa."],
    ["Let's go!", "Los geht’s!", "¡Vamos!", "C’est parti !", "Si parte!"],
    ["Two microphones. One shared stage.", "Zwei Mikros. Eine gemeinsame Bühne.", "Dos micros. Un escenario para todos.", "Deux micros. Une scène à partager.", "Due microfoni. Un palco da condividere."],
    ["Sing your hearts out", "Zusammen alles geben", "Cantad con el corazón", "Chantez de tout cœur", "Cantate con il cuore"],
    ["Draw a song", "Song ziehen", "Sortea una canción", "Tire une chanson", "Estrai una canzone"],
    ["Gather your friends", "Freunde einladen", "Reúne a tus amigos", "Rassemble tes amis", "Riunisci gli amici"],
    ["Two microphones. Big moments.", "Zwei Mikros. Große Momente.", "Dos micros. Grandes momentos.", "Deux micros. De grands moments.", "Due microfoni. Grandi momenti."],
    ["Choose a profile or join as a guest.", "Wählt ein Profil oder singt als Gast mit.", "Elegid un perfil o cantad como invitados.", "Choisissez un profil ou chantez en invité.", "Scegliete un profilo o cantate come ospiti."],
    ["Pick your people. Share the spotlight.", "Eure Stimmen. Euer großer Auftritt.", "Vuestras voces. Vuestro gran momento.", "Vos voix. Votre grand moment.", "Le vostre voci. Il vostro momento."],
    ["Who's taking the stage?", "Wer erobert die Bühne?", "¿Quién sube al escenario?", "Qui monte sur scène ?", "Chi sale sul palco?"],
    ["Left/Right: change value · Enter / Esc: done", "←/→: Wert ändern · Enter / Esc: fertig", "←/→: cambiar valor · Intro / Esc: listo", "←/→ : modifier · Entrée / Échap : terminer", "←/→: modifica valore · Invio / Esc: fine"],
    ["Arrows / Tab: choose · Enter: select or edit · Esc: back", "Pfeile / Tab: wählen · Enter: öffnen oder bearbeiten · Esc: zurück", "Flechas / Tab: elegir · Intro: seleccionar o editar · Esc: volver", "Flèches / Tab : choisir · Entrée : ouvrir ou modifier · Échap : retour", "Frecce / Tab: scegli · Invio: apri o modifica · Esc: indietro"],
    ["Guest", "Gast", "Invitado", "Invité", "Ospite"],
    ["All players", "Alle Spieler", "Todos los jugadores", "Tous les joueurs", "Tutti i giocatori"],
    ["Page {n}", "Seite {n}", "Página {n}", "Page {n}", "Pagina {n}"],
    ["New profile", "Neues Profil", "Nuevo perfil", "Nouveau profil", "Nuovo profilo"],
    ["Create profile", "Profil erstellen", "Crear perfil", "Créer le profil", "Crea profilo"],
    ["Enter a name for the new profile.", "Gib einen Namen für das neue Profil ein.", "Introduce un nombre para el nuevo perfil.", "Saisis un nom pour le nouveau profil.", "Inserisci un nome per il nuovo profilo."],
    ["Recently played first · Type to search", "Zuletzt gespielt zuerst · Tippen zum Suchen", "Más recientes primero · Escribe para buscar", "Derniers joueurs en premier · Saisir pour chercher", "Ultimi giocatori in cima · Digita per cercare"],
    ["Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back", "Pfeile / Tab: wählen · Enter: bestätigen · Bild↑/↓: Seite · Esc: zurück", "Flechas / Tab: elegir · Intro: seleccionar · RePág/AvPág: página · Esc: volver", "Flèches / Tab : choisir · Entrée : sélectionner · Page↑/↓ : page · Échap : retour", "Frecce / Tab: scegli · Invio: seleziona · Pag↑/↓: pagina · Esc: indietro"],
    ["Select a player to choose a profile. Unassigned players are guests.", "Wähle einen Spieler und sein Profil. Ohne Profil spielst du als Gast.", "Elige un jugador y su perfil. Sin perfil se juega como invitado.", "Choisis un joueur et son profil. Sans profil, tu joues en invité.", "Scegli un giocatore e il suo profilo. Senza profilo giochi come ospite."],
    ["No matching player profile.", "Kein passendes Spielerprofil.", "No hay perfil coincidente.", "Aucun profil correspondant.", "Nessun profilo corrispondente."],
    ["Stats", "Statistiken", "Estadísticas", "Statistiques", "Statistiche"],
    ["Overview", "Übersicht", "Resumen", "Vue d’ensemble", "Panoramica"],
    ["Songs", "Songs", "Canciones", "Chansons", "Brani"],
    ["Players", "Spieler", "Jugadores", "Joueurs", "Giocatori"],
    ["Search", "Suche", "Buscar", "Rechercher", "Cerca"],
    ["All", "Alle", "Todos", "Tous", "Tutti"],
    ["Mode", "Modus", "Modo", "Mode", "Modalità"],
    ["Rules", "Regeln", "Reglas", "Règles", "Regole"],
    ["All time", "Gesamter Zeitraum", "Todo el tiempo", "Toute la période", "Sempre"],
    ["Last 30 days", "Letzte 30 Tage", "Últimos 30 días", "30 derniers jours", "Ultimi 30 giorni"],
    ["Last 7 days", "Letzte 7 Tage", "Últimos 7 días", "7 derniers jours", "Ultimi 7 giorni"],
    ["Sort ↑", "Sortierung ↑", "Orden ↑", "Tri ↑", "Ordine ↑"],
    ["Sort ↓", "Sortierung ↓", "Orden ↓", "Tri ↓", "Ordine ↓"],
    ["Tournament history", "Turnierverlauf", "Historial de torneos", "Historique des tournois", "Cronologia tornei"],
    ["Finished only", "Nur abgeschlossen", "Solo terminados", "Terminés uniquement", "Solo completati"],
    ["All tournaments", "Alle Turniere", "Todos los torneos", "Tous les tournois", "Tutti i tornei"],
    ["Song plays", "Lieddurchläufe", "Canciones cantadas", "Chansons chantées", "Brani cantati"],
    ["Performances", "Gesangsergebnisse", "Interpretaciones", "Interprétations", "Esibizioni"],
    ["Finished", "Abgeschlossen", "Terminados", "Terminés", "Completati"],
    ["Performance history", "Ergebnisverlauf", "Historial de resultados", "Historique des résultats", "Cronologia risultati"],
    ["Loading statistics…", "Statistiken werden geladen…", "Cargando estadísticas…", "Chargement des statistiques…", "Caricamento statistiche…"],
    ["Statistics unavailable. Retry saving.", "Statistiken nicht verfügbar. Mit F5 erneut versuchen.", "Estadísticas no disponibles. Reintenta con F5.", "Statistiques indisponibles. Réessaie avec F5.", "Statistiche non disponibili. Riprova con F5."],
    ["Page {page} · {total} results", "Seite {page} · {total} Ergebnisse", "Página {page} · {total} resultados", "Page {page} · {total} résultats", "Pagina {page} · {total} risultati"],
    ["Recording since", "Erfassung seit", "Registro desde", "Enregistrement depuis", "Registrazione dal"],
    ["Retry saving", "Erneut speichern", "Reintentar guardado", "Réessayer l’enregistrement", "Riprova salvataggio"],
    ["Saving statistics…", "Statistiken werden gespeichert…", "Guardando estadísticas…", "Enregistrement des statistiques…", "Salvataggio statistiche…"],
    ["Statistics saved", "Statistiken gespeichert", "Estadísticas guardadas", "Statistiques enregistrées", "Statistiche salvate"],
    ["Results are not saved. Retry or press Q to quit without saving.", "Ergebnisse nicht gespeichert. Erneut versuchen oder mit Q ohne Speichern beenden.", "Resultados sin guardar. Reintenta o pulsa Q para salir sin guardar.", "Résultats non enregistrés. Réessaie ou Q pour quitter sans enregistrer.", "Risultati non salvati. Riprova o premi Q per uscire senza salvare."],
    ["Choose player profile", "Spielerprofil auswählen", "Elegir perfil", "Choisir un profil", "Scegli profilo"],
    ["This player is already in the roster.", "Dieser Spieler ist bereits ausgewählt.", "Este jugador ya está seleccionado.", "Ce joueur est déjà sélectionné.", "Questo giocatore è già selezionato."],
    ["Song", "Song", "Canción", "Chanson", "Brano"],
    ["Artist", "Interpret", "Artista", "Artiste", "Artista"],
    ["Last played", "Zuletzt gesungen", "Última vez", "Dernière fois", "Ultima volta"],
    ["Best", "Bestwert", "Mejor", "Meilleur", "Migliore"],
    ["Average", "Durchschnitt", "Promedio", "Moyenne", "Media"],
    ["Date", "Datum", "Fecha", "Date", "Data"],
    ["Status", "Status", "Estado", "Statut", "Stato"],
    ["Participations", "Teilnahmen", "Participaciones", "Participations", "Partecipazioni"],
    ["Wins", "Siege", "Victorias", "Victoires", "Vittorie"],
    ["Shared wins", "Geteilte Siege", "Victorias compartidas", "Victoires partagées", "Vittorie condivise"],
    ["Win rate", "Siegquote", "Porcentaje ganado", "Taux de victoire", "Percentuale vittorie"],
    ["mixed", "Gemischt", "Mixta", "Mixte", "Mista"],
    ["sing", "Singen", "Cantar", "Chanter", "Canta"],
    ["challenge", "Challenge", "Challenge", "Challenge", "Challenge"],
    ["completed", "Abgeschlossen", "Completado", "Terminé", "Completato"],
    ["aborted", "Abgebrochen", "Abandonado", "Abandonné", "Abbandonato"],
    ["failed", "Fehlgeschlagen", "Fallido", "Échec", "Fallito"],
    ["interrupted", "Unterbrochen", "Interrumpido", "Interrompu", "Interrotto"],
    ["in_progress", "Läuft", "En curso", "En cours", "In corso"],
    ["Recording paused · F5: retry", "Erfassung pausiert · F5: erneut versuchen", "Registro pausado · F5: reintentar", "Enregistrement suspendu · F5 : réessayer", "Registrazione sospesa · F5: riprova"],
    ["F5: retry saving · F6: continue without recording", "F5: Speichern erneut versuchen · F6: ohne Erfassung fortfahren", "F5: reintentar · F6: continuar sin registrar", "F5 : réessayer · F6 : continuer sans enregistrer", "F5: riprova · F6: continua senza registrare"],
    ["Completed rounds stay in statistics. This tournament cannot be resumed.", "Abgeschlossene Runden bleiben gespeichert. Das Turnier kann nicht fortgesetzt werden.", "Las rondas completadas quedan guardadas. No se puede reanudar este torneo.", "Les manches terminées restent enregistrées. Ce tournoi ne pourra pas reprendre.", "I turni completati restano salvati. Il torneo non può essere ripreso."],
    ["Length: {duration}", "Länge: {duration}", "Duración: {duration}", "Durée : {duration}", "Durata: {duration}"],
    ["Challenge", "Challenge", "Challenge", "Challenge", "Challenge"],
    ["VS", "VS", "VS", "VS", "VS"],
    ["Rounds", "Runden", "Rondas", "Manches", "Turni"],
    ["Win: 2 points · Draw: 1 · Tie-break: score difference", "Sieg: 2 Punkte · Remis: 1 · Bei Gleichstand: Punktedifferenz", "Victoria: 2 puntos · Empate: 1 · Desempate: diferencia", "Victoire : 2 points · Nul : 1 · Départage : différence", "Vittoria: 2 punti · Pareggio: 1 · Spareggio: differenza"],
    ["Round {n} of {total}", "Runde {n} von {total}", "Ronda {n} de {total}", "Manche {n} sur {total}", "Turno {n} di {total}"],
    ["Microphone {n}", "Mikrofon {n}", "Micrófono {n}", "Micro {n}", "Microfono {n}"],
    ["All songs", "Alle Songs", "Todas las canciones", "Toutes les chansons", "Tutte le canzoni"],
    ["Category", "Kategorie", "Categoría", "Catégorie", "Categoria"],
    ["Draw song", "Song ziehen", "Sortear canción", "Tirer une chanson", "Sorteggia canzone"],
    ["Final standings", "Endstand", "Clasificación final", "Classement final", "Classifica finale"],
    ["Standings", "Rangliste", "Clasificación", "Classement", "Classifica"],
    ["Rank", "Platz", "Puesto", "Rang", "Posto"],
    ["Player", "Spieler", "Jugador", "Joueur", "Giocatore"],
    ["Played", "Spiele", "Jugadas", "Jouées", "Partite"],
    ["W / D / L", "S / U / N", "V / E / D", "V / N / D", "V / P / S"],
    ["Difference", "Differenz", "Diferencia", "Différence", "Differenza"],
    ["Points", "Punkte", "Puntos", "Points", "Punti"],
    ["Finish challenge", "Challenge beenden", "Finalizar Challenge", "Terminer le Challenge", "Termina Challenge"],
    ["Next round", "Nächste Runde", "Siguiente ronda", "Manche suivante", "Prossimo turno"],
    ["Enter: continue · Esc: leave challenge", "Enter: weiter · Esc: Challenge verlassen", "Intro: continuar · Esc: salir del Challenge", "Entrée : continuer · Échap : quitter le Challenge", "Invio: continua · Esc: esci dal Challenge"],
    ["No songs available in this category.", "In dieser Kategorie sind keine Songs verfügbar.", "No hay canciones en esta categoría.", "Aucune chanson dans cette catégorie.", "Nessuna canzone in questa categoria."],
    ["Audio unavailable. Retry or use a joker.", "Audio nicht verfügbar. Erneut versuchen oder Joker nutzen.", "Audio no disponible. Reintenta o usa un comodín.", "Audio indisponible. Réessaie ou utilise un joker.", "Audio non disponibile. Riprova o usa un jolly."],
    ["There is no other song to draw. You keep the joker.", "Es gibt keinen anderen Song zum Ziehen. Du behältst den Joker.", "No hay otra canción que sortear. Conservas el comodín.", "Il n’y a pas d’autre chanson à tirer. Tu gardes le joker.", "Non c’è un’altra canzone da sorteggiare. Il jolly resta a te."],
    ["Leave challenge?", "Challenge verlassen?", "¿Salir del Challenge?", "Quitter le Challenge ?", "Uscire dal Challenge?"],

    ["Back", "Zurück", "Atrás", "Retour", "Indietro"],
    ["Quit", "Beenden", "Salir", "Quitter", "Esci"],
    ["Leave", "Verlassen", "Salir", "Quitter", "Esci"],
    ["Cancel", "Abbrechen", "Cancelar", "Annuler", "Annulla"],
    ["Pause", "Pause", "Pausa", "Pause", "Pausa"],
    ["Resume", "Fortsetzen", "Continuar", "Reprendre", "Riprendi"],
    [
        "Difficulty",
        "Schwierigkeit",
        "Dificultad",
        "Difficulté",
        "Difficoltà",
    ],
    [
        "Player count",
        "Spieleranzahl",
        "Jugadores",
        "Joueurs",
        "Giocatori",
    ],
    ["Paused", "Pausiert", "En pausa", "En pause", "In pausa"],
    [
        "Leave this song?",
        "Song verlassen?",
        "¿Dejar esta canción?",
        "Quitter cette chanson ?",
        "Lasciare il brano?",
    ],
    [
        "Uncategorized",
        "Ohne Kategorie",
        "Sin categoría",
        "Sans catégorie",
        "Senza categoria",
    ],
    ["Sing", "Singen", "Cantar", "Chanter", "Canta"],
    [
        "Settings",
        "Einstellungen",
        "Ajustes",
        "Paramètres",
        "Impostazioni",
    ],
    ["Language", "Sprache", "Idioma", "Langue", "Lingua"],
    [
        "Microphones",
        "Mikrofone",
        "Micrófonos",
        "Microphones",
        "Microfoni",
    ],
    ["Theme", "Design", "Tema", "Thème", "Tema"],
    [
        "Background",
        "Hintergrund",
        "Fondo",
        "Arrière-plan",
        "Sfondo",
    ],
    [
        "Collage count",
        "Collage-Anzahl",
        "Vídeos en collage",
        "Vidéos du collage",
        "Video nel collage",
    ],
    [
        "Collage volume",
        "Collage-Lautstärke",
        "Volumen del collage",
        "Volume du collage",
        "Volume del collage",
    ],
    [
        "Collage song length",
        "Collage-Songdauer",
        "Duración por canción",
        "Durée par chanson",
        "Durata per brano",
    ],
    [
        "Video collage",
        "Video-Collage",
        "Collage de vídeos",
        "Collage vidéo",
        "Collage video",
    ],
    [
        "Animation",
        "Animation",
        "Animación",
        "Animation",
        "Animazione",
    ],
    [
        "Tonight, the stage",
        "Die Bühne",
        "Esta noche,",
        "Ce soir, la scène",
        "Stasera il palco",
    ],
    [
        "belongs to you.",
        "gehört heute dir.",
        "el escenario es tuyo.",
        "est à toi.",
        "è tutto tuo.",
    ],
    [
        "MAKE IT YOURS",
        "GANZ NACH DEINEM GESCHMACK",
        "A TU GUSTO",
        "À TON IMAGE",
        "COME PIACE A TE",
    ],
    [
        "Up/Down = choose   Enter = select   Esc = quit",
        "↑/↓ = wählen   Enter = öffnen   Esc = beenden",
        "↑/↓ = elegir   Intro = abrir   Esc = salir",
        "↑/↓ = choisir   Entrée = ouvrir   Échap = quitter",
        "↑/↓ = scegli   Invio = apri   Esc = esci",
    ],
    [
        "Up/Down = choose   Left/Right = change   Enter = select   Esc = back",
        "↑/↓ = wählen   ←/→ = ändern   Enter = öffnen   Esc = zurück",
        "↑/↓ = elegir   ←/→ = cambiar   Intro = abrir   Esc = volver",
        "↑/↓ = choisir   ←/→ = modifier   Entrée = ouvrir   Échap = retour",
        "↑/↓ = scegli   ←/→ = cambia   Invio = apri   Esc = indietro",
    ],
    [
        "Quit Dracanto?",
        "Dracanto beenden?",
        "¿Salir de Dracanto?",
        "Quitter Dracanto ?",
        "Uscire da Dracanto?",
    ],
    [
        "Who is taking the stage?",
        "Wer kommt auf die Bühne?",
        "¿Quién sale al escenario?",
        "Qui monte sur scène ?",
        "Chi sale sul palco?",
    ],
    [
        "Find your next moment",
        "Finde deinen nächsten Song",
        "Encuentra tu canción",
        "Trouve ta chanson",
        "Trova il tuo brano",
    ],
    [
        "Type to search",
        "Tippen zum Suchen",
        "Escribe para buscar",
        "Saisir pour chercher",
        "Scrivi per cercare",
    ],
    [
        "No songs found",
        "Keine Songs gefunden",
        "No hay canciones",
        "Aucune chanson trouvée",
        "Nessun brano trovato",
    ],
    [
        "No matches",
        "Keine Treffer",
        "Sin resultados",
        "Aucun résultat",
        "Nessun risultato",
    ],
    ["browse", "blättern", "explorar", "parcourir", "sfoglia"],
    [
        "category",
        "Kategorie",
        "categoría",
        "catégorie",
        "categoria",
    ],
    [
        "Tab random",
        "Tab Zufall",
        "Tab aleatorio",
        "Tab au hasard",
        "Tab casuale",
    ],
    [
        "Enter play",
        "Enter starten",
        "Intro cantar",
        "Entrée chanter",
        "Invio canta",
    ],
    [
        "Esc back",
        "Esc zurück",
        "Esc volver",
        "Échap retour",
        "Esc indietro",
    ],
    [
        "Mic setup & pitch test",
        "Mikrofone & Stimmtest",
        "Micrófonos y prueba de voz",
        "Micros et test vocal",
        "Microfoni e prova vocale",
    ],
    [
        "1-6 = player   Up/Down = device   Left/Right = channel   Esc = back",
        "1–6 = Spieler   ↑/↓ = Gerät   ←/→ = Kanal   Esc = zurück",
        "1–6 = jugador   ↑/↓ = dispositivo   ←/→ = canal   Esc = volver",
        "1–6 = joueur   ↑/↓ = appareil   ←/→ = canal   Échap = retour",
        "1–6 = giocatore   ↑/↓ = dispositivo   ←/→ = canale   Esc = indietro",
    ],
    [
        "INPUT DEVICES",
        "EINGABEGERÄTE",
        "DISPOSITIVOS DE ENTRADA",
        "PÉRIPHÉRIQUES D’ENTRÉE",
        "DISPOSITIVI DI INGRESSO",
    ],
    [
        "none found",
        "keine gefunden",
        "ninguno encontrado",
        "aucun trouvé",
        "nessuno trovato",
    ],
    [
        "no pitch detected",
        "Keine Tonhöhe erkannt",
        "No se detecta tono",
        "Aucune hauteur détectée",
        "Nessuna altezza rilevata",
    ],
    [
        "RELATIVE (tuning)",
        "RELATIV (Intonation)",
        "RELATIVO (afinación)",
        "RELATIF (justesse)",
        "RELATIVO (intonazione)",
    ],
    [
        "— sing to see tuning —",
        "— Singe, um deine Intonation zu sehen —",
        "— canta para ver la afinación —",
        "— chante pour voir la justesse —",
        "— canta per vedere l’intonazione —",
    ],
    [
        "You made it shine.",
        "Du hast die Bühne gerockt.",
        "Has brillado.",
        "Tu as brillé.",
        "Hai brillato.",
    ],
    [
        "POINTS / 10 000",
        "PUNKTE / 10 000",
        "PUNTOS / 10 000",
        "POINTS / 10 000",
        "PUNTI / 10 000",
    ],
    [
        "Notes hit",
        "Noten getroffen",
        "Notas acertadas",
        "Notes réussies",
        "Note riuscite",
    ],
    [
        "Best streak",
        "Längste Serie",
        "Mejor racha",
        "Meilleure série",
        "Serie migliore",
    ],
    [
        "Perfect note!",
        "Perfekter Ton!",
        "¡Nota perfecta!",
        "Note parfaite !",
        "Nota perfetta!",
    ],
    [
        "Golden moment!",
        "Goldener Moment!",
        "¡Momento dorado!",
        "Moment en or !",
        "Momento d’oro!",
    ],
    ["easy", "Leicht", "Fácil", "Facile", "Facile"],
    ["medium", "Mittel", "Medio", "Moyen", "Medio"],
    ["hard", "Schwer", "Difícil", "Difficile", "Difficile"],
    [
        "Player {n}",
        "Spieler {n}",
        "Jugador {n}",
        "Joueur {n}",
        "Giocatore {n}",
    ],
    [
        "{n} in a row!",
        "{n} in Folge!",
        "¡{n} seguidas!",
        "{n} de suite !",
        "{n} di fila!",
    ],
    [
        "{device} · channel {channel}",
        "{device} · Kanal {channel}",
        "{device} · canal {channel}",
        "{device} · canal {channel}",
        "{device} · canale {channel}",
    ],
    [
        "PLAYER {n} — ABSOLUTE",
        "SPIELER {n} — ABSOLUT",
        "JUGADOR {n} — ABSOLUTO",
        "JOUEUR {n} — ABSOLU",
        "GIOCATORE {n} — ASSOLUTO",
    ],
    [
        "{pitch} semitones   {hz} Hz",
        "{pitch} Halbtöne   {hz} Hz",
        "{pitch} semitonos   {hz} Hz",
        "{pitch} demi-tons   {hz} Hz",
        "{pitch} semitoni   {hz} Hz",
    ],
    [
        "{cents} cents",
        "{cents} Cent",
        "{cents} cents",
        "{cents} cents",
        "{cents} cent",
    ],
    ["Lyrics size", "Liedtextgröße", "Tamaño de la letra", "Taille des paroles", "Dimensione del testo"],
    ["Large", "Groß", "Grande", "Grande", "Grande"],
    ["Sound effects", "Klangeffekte", "Efectos de sonido", "Effets sonores", "Effetti sonori"],
    ["Picture offset", "Bildversatz", "Desfase de imagen", "Décalage de l’image", "Sfasamento immagine"],
    ["Many TVs show the picture later than they play the sound. This shifts notes, lyrics and video so that both match again. Select it for a test with a circle and a click: raise it if the circle flashes too late, lower it if it flashes too early.", "Bei vielen Fernsehern kommt das Bild später als der Ton. Diese Einstellung verschiebt Noten, Liedtext und Video, damit Bild und Ton wieder zusammenpassen. Wähle sie zum Testen aus, dann leuchtet zu jedem Klick ein Kreis auf: Kommt der Kreis zu spät, erhöhe den Wert. Kommt er zu früh, senke ihn.", "En muchas teles, la imagen llega después del sonido. Este ajuste desplaza notas, letra y vídeo para que imagen y sonido vuelvan a coincidir. Selecciónalo para probar con un círculo y un clic: aumenta el valor si el círculo se ilumina demasiado tarde y redúcelo si se ilumina demasiado pronto.", "Sur beaucoup de télés, l’image arrive après le son. Ce réglage décale les notes, les paroles et la vidéo pour que l’image colle à nouveau au son. Sélectionne-le pour faire un test avec un cercle et un clic : augmente la valeur si le cercle s’allume trop tard, baisse-la s’il s’allume trop tôt.", "Su molte TV l’immagine arriva dopo il suono. Questa impostazione sposta note, testo e video per farli coincidere di nuovo con il suono. Selezionala per fare una prova con un cerchio e un clic: aumenta il valore se il cerchio lampeggia troppo tardi, riducilo se lampeggia troppo presto."],
    ["Tab switches between the channel and these settings.", "Tab wechselt zwischen dem Kanal und diesen Einstellungen.", "Tab cambia entre el canal y estos ajustes.", "Tab passe du canal à ces réglages.", "Tab passa tra il canale e queste impostazioni."],
    ["View", "Ansicht", "Vista", "Vue", "Vista"],
    ["Flawless!", "Makellos!", "¡Impecable!", "Sans faute !", "Impeccabile!"],
    ["Almost!", "Fast!", "¡Casi!", "Presque !", "Quasi!"],
    ["Vibrato!", "Vibrato!", "¡Vibrato!", "Vibrato !", "Vibrato!"],
    ["Choose another song", "Nächsten Song wählen", "Elegir otra canción", "Choisir une autre chanson", "Scegli un altro brano"],
    ["Mic delay {old} → {new} ms fits the singing better", "Mikrofonverzögerung {old} → {new} ms passt besser zum Gesang", "Retardo del micro {old} → {new} ms: se ajusta mejor al canto", "Retard du micro {old} → {new} ms : mieux calé sur le chant", "Ritardo microfono {old} → {new} ms: si adatta meglio al canto"],
    ["Favorites", "Favoriten", "Favoritas", "Favoris", "Preferite"],
    ["New", "Neu", "Nuevas", "Nouveautés", "Nuove"],
    ["Never sung", "Nie gesungen", "Nunca cantadas", "Jamais chantées", "Mai cantate"],
    ["Most sung", "Meistgesungen", "Más cantadas", "Les plus chantées", "Le più cantate"],
    ["Title", "Titel", "Título", "Titre", "Titolo"],
    ["Year", "Jahr", "Año", "Année", "Anno"],
    ["Length", "Länge", "Duración", "Durée", "Durata"],
    ["Loading songs…", "Songs werden geladen…", "Cargando canciones…", "Chargement des chansons…", "Caricamento canzoni…"],
    ["Esc clears the search", "Esc löscht die Suche", "Esc borra la búsqueda", "Échap efface la recherche", "Esc cancella la ricerca"],
    ["Add song folders to {path} and restart the game", "Lege Songordner in {path} ab und starte das Spiel neu", "Añade carpetas de canciones a {path} y reinicia el juego", "Ajoute des dossiers de chansons dans {path} et relance le jeu", "Aggiungi cartelle di canzoni in {path} e riavvia il gioco"],
    // The song editor and duets.
    ["Part", "Stimme", "Voz", "Voix", "Voce"],
    ["General", "Allgemein", "General", "Général", "Generale"],
    ["Saving", "Speichern", "Guardar", "Sauvegarde", "Salvataggio"],
    ["Moving around", "Navigation", "Navegación", "Navigation", "Navigazione"],
    ["Listening", "Anhören", "Escuchar", "Écoute", "Ascolto"],
    ["Kinds of notes", "Notentypen", "Tipos de notas", "Types de notes", "Tipi di note"],
    ["Pitch", "Tonhöhe", "Tono", "Hauteur", "Altezza"],
    ["Singing the notes", "Tonhöhen einsingen", "Cantar las notas", "Chanter les notes", "Cantare le note"],
    ["Position and length", "Position und Länge", "Posición y duración", "Position et durée", "Posizione e durata"],
    ["Lyrics and lines", "Text und Zeilen", "Letra y frases", "Paroles et phrases", "Testo e frasi"],
    ["Preview", "Vorschau", "Vista previa", "Extrait", "Anteprima"],
    ["Duet", "Duett", "Dueto", "Duo", "Duetto"],
    ["GAP and VideoGap", "GAP und VideoGap", "GAP y VideoGap", "GAP et VideoGap", "GAP e VideoGap"],
    ["BPM", "BPM", "BPM", "BPM", "BPM"],
    ["Copying lines", "Zeilen kopieren", "Copiar frases", "Copier des phrases", "Copiare le frasi"],
    ["Open or close this help", "Diese Hilfe öffnen oder schließen", "Abrir o cerrar esta ayuda", "Ouvrir ou fermer cette aide", "Apri o chiudi questa guida"],
    ["Leave the editor", "Editor verlassen", "Salir del editor", "Quitter l’éditeur", "Esci dall’editor"],
    ["Undo", "Rückgängig", "Deshacer", "Annuler", "Annulla"],
    ["Redo", "Wiederholen", "Rehacer", "Rétablir", "Ripeti"],
    ["Open the editor from the song list", "Editor aus der Songliste öffnen", "Abrir el editor desde la lista de canciones", "Ouvrir l’éditeur depuis la liste des chansons", "Apri l’editor dall’elenco dei brani"],
    ["Save the song", "Song speichern", "Guardar la canción", "Enregistrer la chanson", "Salva il brano"],
    ["Save the song with #RELATIVE", "Song mit #RELATIVE speichern", "Guardar la canción con #RELATIVE", "Enregistrer la chanson avec #RELATIVE", "Salva il brano con #RELATIVE"],
    ["Load the song from the file again", "Song neu aus der Datei laden", "Volver a cargar la canción desde el archivo", "Recharger la chanson depuis le fichier", "Ricarica il brano dal file"],
    ["Previous line", "Vorherige Zeile", "Frase anterior", "Phrase précédente", "Frase precedente"],
    ["Next line", "Nächste Zeile", "Frase siguiente", "Phrase suivante", "Frase successiva"],
    ["Previous note", "Vorherige Note", "Nota anterior", "Note précédente", "Nota precedente"],
    ["Next note", "Nächste Note", "Nota siguiente", "Note suivante", "Nota successiva"],
    ["Note: song", "Note: Song", "Nota: canción", "Note : chanson", "Nota: brano"],
    ["Note: tone", "Note: Ton", "Nota: sintetizador", "Note : synthé", "Nota: tono"],
    ["Note: song and tone", "Note: Song und Ton", "Nota: canción y sintetizador", "Note : chanson et synthé", "Nota: brano e tono"],
    ["Line: song and clicks", "Zeile: Song und Klicks", "Frase: canción y clics", "Phrase : chanson et clics", "Frase: brano e clic"],
    ["Line: tones and clicks", "Zeile: Töne und Klicks", "Frase: sintetizador y clics", "Phrase : synthé et clics", "Frase: toni e clic"],
    ["Line: song, tones and clicks", "Zeile: Song, Töne und Klicks", "Frase: canción, sintetizador y clics", "Phrase : chanson, synthé et clics", "Frase: brano, toni e clic"],
    ["From this line to the end: song and clicks", "Ab dieser Zeile bis zum Ende: Song und Klicks", "Desde esta frase hasta el final: canción y clics", "De cette phrase à la fin : chanson et clics", "Da questa frase fino alla fine: brano e clic"],
    ["From this line to the end: tones and clicks", "Ab dieser Zeile bis zum Ende: Töne und Klicks", "Desde esta frase hasta el final: sintetizador y clics", "De cette phrase à la fin : synthé et clics", "Da questa frase fino alla fine: toni e clic"],
    ["From this line to the end: song, tones and clicks", "Ab dieser Zeile bis zum Ende: Song, Töne und Klicks", "Desde esta frase hasta el final: canción, sintetizador y clics", "De cette phrase à la fin : chanson, synthé et clics", "Da questa frase fino alla fine: brano, toni e clic"],
    ["From this line to the end: song and video", "Ab dieser Zeile bis zum Ende: Song und Video", "Desde esta frase hasta el final: canción y vídeo", "De cette phrase à la fin : chanson et vidéo", "Da questa frase fino alla fine: brano e video"],
    ["From this line to the end: song, video and clicks", "Ab dieser Zeile bis zum Ende: Song, Video und Klicks", "Desde esta frase hasta el final: canción, vídeo y clics", "De cette phrase à la fin : chanson, vidéo et clics", "Da questa frase fino alla fine: brano, video e clic"],
    ["Song volume {n} %", "Songlautstärke {n} %", "Volumen de la canción {n} %", "Volume de la chanson {n} %", "Volume del brano {n}%"],
    ["Golden note on or off", "Goldene Note setzen oder aufheben", "Activar o desactivar la nota dorada", "Activer ou désactiver la note dorée", "Attiva o disattiva la nota dorata"],
    ["Freestyle note on or off", "Freestyle-Note setzen oder aufheben", "Activar o desactivar la nota freestyle", "Activer ou désactiver la note freestyle", "Attiva o disattiva la nota freestyle"],
    ["Pitch of the note {n}", "Tonhöhe der Note {n}", "Tono de la nota {n}", "Hauteur de la note {n}", "Altezza della nota {n}"],
    ["Pitch of the line {n}", "Tonhöhe der Zeile {n}", "Tono de la frase {n}", "Hauteur de la phrase {n}", "Altezza della frase {n}"],
    ["Pitch of the whole part {n}", "Tonhöhe der ganzen Stimme {n}", "Tono de toda la voz {n}", "Hauteur de toute la voix {n}", "Altezza di tutta la voce {n}"],
    ["Give the note the pitch you sang last", "Note auf die zuletzt gesungene Tonhöhe setzen", "Dar a la nota el último tono que has cantado", "Donner à la note la dernière hauteur que tu as chantée", "Dai alla nota l’ultima altezza che hai cantato"],
    ["Record your voice for this line", "Diese Zeile einsingen", "Grabar tu voz en esta frase", "Enregistrer ta voix sur cette phrase", "Registra la tua voce per questa frase"],
    ["Record your voice from this line to the end", "Ab dieser Zeile bis zum Ende einsingen", "Grabar tu voz desde esta frase hasta el final", "Enregistrer ta voix à partir de cette phrase jusqu’à la fin", "Registra la tua voce da questa frase fino alla fine"],
    ["Delete the line", "Zeile löschen", "Eliminar la frase", "Supprimer la phrase", "Elimina la frase"],
    ["Delete the note", "Note löschen", "Eliminar la nota", "Supprimer la note", "Elimina la nota"],
    ["Split the note", "Note teilen", "Dividir la nota", "Diviser la note", "Dividi la nota"],
    ["Move the note to the left", "Note nach links verschieben", "Mover la nota a la izquierda", "Déplacer la note vers la gauche", "Sposta la nota a sinistra"],
    ["Move the note to the right", "Note nach rechts verschieben", "Mover la nota a la derecha", "Déplacer la note vers la droite", "Sposta la nota a destra"],
    ["Move the start of the note to the left", "Notenanfang nach links verschieben", "Mover el inicio de la nota a la izquierda", "Déplacer le début de la note vers la gauche", "Sposta l’inizio della nota a sinistra"],
    ["Move the start of the note to the right", "Notenanfang nach rechts verschieben", "Mover el inicio de la nota a la derecha", "Déplacer le début de la note vers la droite", "Sposta l’inizio della nota a destra"],
    ["Move the end of the note to the left", "Notenende nach links verschieben", "Mover el final de la nota a la izquierda", "Déplacer la fin de la note vers la gauche", "Sposta la fine della nota a sinistra"],
    ["Move the end of the note to the right", "Notenende nach rechts verschieben", "Mover el final de la nota a la derecha", "Déplacer la fin de la note vers la droite", "Sposta la fine della nota a destra"],
    ["Make the note longer, even while listening", "Note verlängern, auch beim Anhören", "Alargar la nota, incluso mientras escuchas", "Allonger la note, même pendant l’écoute", "Allunga la nota, anche durante l’ascolto"],
    ["Move all notes from here on to the left", "Alle Noten ab hier nach links verschieben", "Mover a la izquierda todas las notas a partir de aquí", "Déplacer vers la gauche toutes les notes à partir d’ici", "Sposta a sinistra tutte le note da qui in poi"],
    ["Move all notes from here on to the right", "Alle Noten ab hier nach rechts verschieben", "Mover a la derecha todas las notas a partir de aquí", "Déplacer vers la droite toutes les notes à partir d’ici", "Sposta a destra tutte le note da qui in poi"],
    ["Type the text of the notes", "Text der Noten eintippen", "Escribir el texto de las notas", "Saisir le texte des notes", "Scrivi il testo delle note"],
    ["Move the text from here on to the next notes of the line", "Text ab hier auf die nächsten Noten der Zeile verschieben", "Desplazar el texto a partir de aquí a las siguientes notas de la frase", "Décaler le texte à partir d’ici sur les notes suivantes de la phrase", "Sposta il testo da qui in poi sulle note successive della frase"],
    ["Recalculate all line breaks", "Alle Zeilenwechsel neu setzen", "Recalcular todos los cambios de frase", "Recalculer tous les sauts de phrase", "Ricalcola tutti i cambi di frase"],
    ["Start every line with a capital letter", "Jede Zeile mit einem Großbuchstaben beginnen", "Empezar todas las frases con mayúscula", "Commencer chaque phrase par une majuscule", "Inizia ogni frase con la maiuscola"],
    ["Remove unnecessary spaces in all lines", "Überflüssige Leerzeichen in allen Zeilen entfernen", "Quitar los espacios sobrantes de todas las frases", "Supprimer les espaces inutiles dans toutes les phrases", "Rimuovi gli spazi superflui da tutte le frasi"],
    ["Start a new line at this note", "Mit dieser Note eine neue Zeile beginnen", "Empezar una frase nueva en esta nota", "Commencer une nouvelle phrase à cette note", "Inizia una nuova frase da questa nota"],
    ["Join the line with the next one", "Zeile mit der nächsten verbinden", "Unir la frase con la siguiente", "Fusionner la phrase avec la suivante", "Unisci la frase alla successiva"],
    ["Set or remove the start of the preview", "Anfang der Vorschau setzen oder entfernen", "Definir o quitar el inicio de la vista previa", "Définir ou retirer le début de l’extrait", "Imposta o rimuovi l’inizio dell’anteprima"],
    ["Go to the start of the preview", "Zum Anfang der Vorschau springen", "Ir al inicio de la vista previa", "Aller au début de l’extrait", "Vai all’inizio dell’anteprima"],
    ["Set or remove the start of the medley", "Anfang des Medleys setzen oder entfernen", "Definir o quitar el inicio del medley", "Définir ou retirer le début du medley", "Imposta o rimuovi l’inizio del medley"],
    ["Set or remove the end of the medley", "Ende des Medleys setzen oder entfernen", "Definir o quitar el final del medley", "Définir ou retirer la fin du medley", "Imposta o rimuovi la fine del medley"],
    ["Go to the start of the medley", "Zum Anfang des Medleys springen", "Ir al inicio del medley", "Aller au début du medley", "Vai all’inizio del medley"],
    ["Go to the end of the medley", "Zum Ende des Medleys springen", "Ir al final del medley", "Aller à la fin du medley", "Vai alla fine del medley"],
    ["Play the medley", "Medley abspielen", "Reproducir el medley", "Écouter le medley", "Riproduci il medley"],
    ["Add or remove the second part", "Zweite Stimme hinzufügen oder entfernen", "Añadir o quitar la segunda voz", "Ajouter ou retirer la deuxième voix", "Aggiungi o rimuovi la seconda voce"],
    ["Go to part {n}", "Zu Stimme {n} wechseln", "Ir a la voz {n}", "Aller à la voix {n}", "Vai alla voce {n}"],
    ["Copy the line to part {n}", "Zeile in Stimme {n} kopieren", "Copiar la frase a la voz {n}", "Copier la phrase vers la voix {n}", "Copia la frase nella voce {n}"],
    ["Move the line to part {n}", "Zeile in Stimme {n} verschieben", "Mover la frase a la voz {n}", "Déplacer la phrase vers la voix {n}", "Sposta la frase nella voce {n}"],
    ["GAP {n}", "GAP {n}", "GAP {n}", "GAP {n}", "GAP {n}"],
    ["VideoGap {n}", "VideoGap {n}", "VideoGap {n}", "VideoGap {n}", "VideoGap {n}"],
    ["BPM {n}", "BPM {n}", "BPM {n}", "BPM {n}", "BPM {n}"],
    ["Type the BPM, the notes keep their time", "BPM eintippen, die Noten behalten ihre Zeit", "Escribir los BPM sin desplazar las notas", "Saisir le BPM sans décaler les notes", "Scrivi i BPM senza spostare le note"],
    ["Double the BPM, the notes keep their time", "BPM verdoppeln, die Noten behalten ihre Zeit", "Duplicar los BPM sin desplazar las notas", "Doubler le BPM sans décaler les notes", "Raddoppia i BPM senza spostare le note"],
    ["Halve the BPM, the notes keep their time", "BPM halbieren, die Noten behalten ihre Zeit", "Reducir los BPM a la mitad sin desplazar las notas", "Diviser le BPM par deux sans décaler les notes", "Dimezza i BPM senza spostare le note"],
    ["Mark the line for pasting", "Zeile zum Einfügen markieren", "Marcar la frase para pegarla", "Marquer la phrase à coller", "Segna la frase da incollare"],
    ["Paste only the text of the marked line", "Nur den Text der markierten Zeile einfügen", "Pegar solo el texto de la frase marcada", "Coller seulement le texte de la phrase marquée", "Incolla solo il testo della frase segnata"],
    ["Paste text and notes of the marked line", "Text und Noten der markierten Zeile einfügen", "Pegar el texto y las notas de la frase marcada", "Coller le texte et les notes de la phrase marquée", "Incolla testo e note della frase segnata"],
    ["Paste only the notes of the marked line", "Nur die Noten der markierten Zeile einfügen", "Pegar solo las notas de la frase marcada", "Coller seulement les notes de la phrase marquée", "Incolla solo le note della frase segnata"],
    ["Paste {n} lines from the marked one on: they replace this line and the next ones", "{n} Zeilen ab der markierten einfügen: Sie ersetzen die Zeilen ab hier", "Pegar {n} frases desde la marcada: sustituyen a la frase actual y a las siguientes", "Coller {n} phrases depuis la phrase marquée : elles remplacent la phrase actuelle et les suivantes", "Incolla {n} frasi a partire da quella segnata: sostituiscono questa e le successive"],
    ["Paste {n} lines from the marked one on: the first replaces this line, the others follow as new ones", "{n} Zeilen ab der markierten einfügen: Die erste ersetzt diese, der Rest kommt neu dahinter", "Pegar {n} frases desde la marcada: la primera sustituye a la frase actual y las demás se insertan detrás", "Coller {n} phrases depuis la phrase marquée : la 1re remplace la phrase actuelle, les autres s’ajoutent après", "Incolla {n} frasi a partire da quella segnata: la prima sostituisce questa, le altre la seguono"],
    ["Saved. Mistakes in the notes: {n}. {first}", "Gespeichert. Fehler in den Noten: {n}. {first}", "Guardado. Errores en las notas: {n}. {first}", "Enregistré. Erreurs dans les notes : {n}. {first}", "Salvato. Errori nelle note: {n}. {first}"],
    ["Saved without the medley. Mistakes in the notes: {n}. {first}", "Ohne das Medley gespeichert. Fehler in den Noten: {n}. {first}", "Guardado sin el medley. Errores en las notas: {n}. {first}", "Enregistré sans le medley. Erreurs dans les notes : {n}. {first}", "Salvato senza il medley. Errori nelle note: {n}. {first}"],
    ["Song volume: {n} %", "Songlautstärke: {n} %", "Volumen de la canción: {n} %", "Volume de la chanson : {n} %", "Volume del brano: {n}%"],
    ["Lines pasted: {n}", "Eingefügte Zeilen: {n}", "Frases pegadas: {n}", "Phrases collées : {n}", "Frasi incollate: {n}"],
    ["Line copied to part {n}", "Zeile in Stimme {n} kopiert", "Frase copiada a la voz {n}", "Phrase copiée vers la voix {n}", "Frase copiata nella voce {n}"],
    ["Line moved to part {n}", "Zeile in Stimme {n} verschoben", "Frase movida a la voz {n}", "Phrase déplacée vers la voix {n}", "Frase spostata nella voce {n}"],
    ["Length of the medley: {seconds} s", "Länge des Medleys: {seconds} s", "Duración del medley: {seconds} s", "Durée du medley : {seconds} s", "Durata del medley: {seconds} s"],
    ["There are unsaved changes from last time. {key} brings them back.", "Vom letzten Mal gibt es ungespeicherte Änderungen. {key} holt sie zurück.", "Hay cambios sin guardar de la última vez. {key} los recupera.", "Il reste des modifications non enregistrées de la dernière fois. {key} les récupère.", "Ci sono modifiche non salvate dell’ultima volta. {key} le recupera."],
    ["This works only from part {n}.", "Das geht nur von Stimme {n} aus.", "Esto solo funciona desde la voz {n}.", "Cela ne marche que depuis la voix {n}.", "Funziona solo dalla voce {n}."],
    ["File saved", "Datei gespeichert", "Archivo guardado", "Fichier enregistré", "File salvato"],
    ["File saved, but without the medley: it does not work with #RELATIVE.", "Datei gespeichert, aber ohne das Medley: Es geht nicht zusammen mit #RELATIVE.", "Archivo guardado, pero sin el medley: no es compatible con #RELATIVE.", "Fichier enregistré, mais sans le medley : il est incompatible avec #RELATIVE.", "File salvato, ma senza il medley: non è compatibile con #RELATIVE."],
    ["Song loaded again", "Song neu geladen", "Canción cargada de nuevo", "Chanson rechargée", "Brano ricaricato"],
    ["These are the unsaved changes from last time.", "Das sind die ungespeicherten Änderungen vom letzten Mal.", "Estos son los cambios sin guardar de la última vez.", "Voici les modifications non enregistrées de la dernière fois.", "Queste sono le modifiche non salvate dell’ultima volta."],
    ["Note deleted", "Note gelöscht", "Nota eliminada", "Note supprimée", "Nota eliminata"],
    ["Line deleted", "Zeile gelöscht", "Frase eliminada", "Phrase supprimée", "Frase eliminata"],
    ["Line breaks recalculated", "Zeilenwechsel neu gesetzt", "Cambios de frase recalculados", "Sauts de phrase recalculés", "Cambi di frase ricalcolati"],
    ["Capital letters set at the start of the lines", "Großbuchstaben am Zeilenanfang gesetzt", "Mayúsculas añadidas al inicio de las frases", "Majuscules ajoutées au début des phrases", "Maiuscole inserite all’inizio delle frasi"],
    ["Unnecessary spaces removed", "Überflüssige Leerzeichen entfernt", "Se quitaron los espacios sobrantes", "Espaces inutiles supprimés", "Spazi superflui rimossi"],
    ["Line marked", "Zeile markiert", "Frase marcada", "Phrase marquée", "Frase segnata"],
    ["Text pasted", "Text eingefügt", "Texto pegado", "Texte collé", "Testo incollato"],
    ["Line pasted", "Zeile eingefügt", "Frase pegada", "Phrase collée", "Frase incollata"],
    ["Notes pasted", "Noten eingefügt", "Notas pegadas", "Notes collées", "Note incollate"],
    ["BPM and note lengths doubled", "BPM und Notenlängen verdoppelt", "Duplicados los BPM y la duración de las notas", "Le BPM et la durée des notes ont doublé", "BPM e durata delle note raddoppiati"],
    ["BPM and note lengths halved", "BPM und Notenlängen halbiert", "Reducidos a la mitad los BPM y la duración de las notas", "Le BPM et la durée des notes ont été divisés par deux", "BPM e durata delle note dimezzati"],
    ["The song is a duet now. Both parts sing the same.", "Der Song ist jetzt ein Duett. Beide Stimmen singen dasselbe.", "Ahora la canción es un dueto. Las dos voces cantan lo mismo.", "La chanson est maintenant un duo. Les deux voix chantent la même chose.", "Ora il brano è un duetto. Le due voci cantano la stessa cosa."],
    ["The song is no longer a duet. Part 1 is left.", "Der Song ist kein Duett mehr. Stimme 1 bleibt übrig.", "La canción ya no es un dueto. Queda la voz 1.", "La chanson n’est plus un duo. Il reste la voix 1.", "Il brano non è più un duetto. Resta la voce 1."],
    ["There is nothing to undo.", "Es gibt nichts rückgängig zu machen.", "No hay nada que deshacer.", "Il n’y a rien à annuler.", "Non c’è nulla da annullare."],
    ["There is nothing to redo.", "Es gibt nichts zu wiederholen.", "No hay nada que rehacer.", "Il n’y a rien à rétablir.", "Non c’è nulla da ripetere."],
    ["The line already starts at this note.", "Die Zeile beginnt schon mit dieser Note.", "La frase ya empieza en esta nota.", "La phrase commence déjà à cette note.", "La frase inizia già da questa nota."],
    ["There is no line after this one.", "Nach dieser Zeile kommt keine mehr.", "No hay ninguna frase después de esta.", "Il n’y a pas de phrase après celle-ci.", "Dopo questa frase non ce ne sono altre."],
    ["The line has no note after this one.", "Nach dieser Note kommt in der Zeile keine mehr.", "En la frase no hay ninguna nota después de esta.", "Dans la phrase, il n’y a pas de note après celle-ci.", "Dopo questa nota non ce ne sono altre nella frase."],
    ["The only note cannot be deleted.", "Die einzige Note lässt sich nicht löschen.", "La única nota no se puede eliminar.", "La seule note ne peut pas être supprimée.", "L’unica nota non può essere eliminata."],
    ["The only line cannot be deleted.", "Die einzige Zeile lässt sich nicht löschen.", "La única frase no se puede eliminar.", "La seule phrase ne peut pas être supprimée.", "L’unica frase non può essere eliminata."],
    ["Mark a line first.", "Markiere zuerst eine Zeile.", "Marca primero una frase.", "Marque d’abord une phrase.", "Prima segna una frase."],
    ["The marked line has more notes than this one.", "Die markierte Zeile hat mehr Noten als diese.", "La frase marcada tiene más notas que esta.", "La phrase marquée a plus de notes que celle-ci.", "La frase segnata ha più note di questa."],
    ["There are not enough lines from here on or from the marked line on.", "Ab hier oder ab der markierten Zeile gibt es zu wenige Zeilen.", "No hay suficientes frases a partir de aquí o de la marcada.", "Il n’y a pas assez de phrases à partir d’ici ou de la phrase marquée.", "Non ci sono abbastanza frasi da qui in poi o da quella segnata in poi."],
    ["A duet cannot have a medley.", "Ein Duett kann kein Medley haben.", "Un dueto no puede tener medley.", "Un duo ne peut pas avoir de medley.", "Un duetto non può avere un medley."],
    ["A song with #RELATIVE cannot have a medley.", "Ein Song mit #RELATIVE kann kein Medley haben.", "Una canción con #RELATIVE no puede tener medley.", "Une chanson avec #RELATIVE ne peut pas avoir de medley.", "Un brano con #RELATIVE non può avere un medley."],
    ["A duet cannot be saved with #RELATIVE.", "Ein Duett lässt sich nicht mit #RELATIVE speichern.", "Un dueto no se puede guardar con #RELATIVE.", "Un duo ne peut pas être enregistré avec #RELATIVE.", "Un duetto non può essere salvato con #RELATIVE."],
    ["The medley has no start yet.", "Das Medley hat noch keinen Anfang.", "Al medley aún le falta el inicio.", "Il manque encore le début du medley.", "Manca ancora l’inizio del medley."],
    ["The medley has no end yet.", "Das Medley hat noch kein Ende.", "Al medley aún le falta el final.", "Il manque encore la fin du medley.", "Manca ancora la fine del medley."],
    ["The medley ends before it starts.", "Das Medley endet, bevor es anfängt.", "El medley termina antes de empezar.", "Le medley se termine avant de commencer.", "Il medley finisce prima di iniziare."],
    ["The start of the preview is not set yet.", "Der Anfang der Vorschau ist noch nicht gesetzt.", "La canción no tiene definido el inicio de la vista previa.", "Le début de l’extrait n’est pas défini.", "Per questo brano l’inizio dell’anteprima non è impostato."],
    ["This works only in a duet.", "Das geht nur in einem Duett.", "Esto solo funciona en un dueto.", "Cela ne marche que dans un duo.", "Funziona solo in un duetto."],
    ["This does not work in a duet.", "Das geht in einem Duett nicht.", "Esto no funciona en un dueto.", "Cela ne marche pas dans un duo.", "In un duetto non funziona."],
    ["The line only partly overlaps a line of the other part.", "Die Zeile überschneidet sich nur teilweise mit einer Zeile der anderen Stimme.", "La frase solo se solapa en parte con una frase de la otra voz.", "La phrase ne chevauche qu’en partie une phrase de l’autre voix.", "La frase si sovrappone solo in parte a una frase dell’altra voce."],
    ["The notes cannot be moved that far.", "So weit lassen sich die Noten nicht verschieben.", "Las notas no se pueden mover tan lejos.", "Les notes ne peuvent pas être déplacées aussi loin.", "Le note non possono essere spostate così lontano."],
    ["This BPM value does not work.", "Dieser BPM-Wert geht nicht.", "Este valor de BPM no es válido.", "Cette valeur de BPM n’est pas valide.", "Questo valore di BPM non va bene."],
    ["The song is still loading.", "Der Song wird noch geladen.", "La canción aún se está cargando.", "La chanson est encore en cours de chargement.", "Il brano è ancora in caricamento."],
    ["The song cannot be played.", "Der Song lässt sich nicht abspielen.", "La canción no se puede reproducir.", "La chanson ne peut pas être lue.", "Il brano non può essere riprodotto."],
    ["The song is over before this note.", "Der Song ist vor dieser Note zu Ende.", "La canción termina antes de esta nota.", "La chanson se termine avant cette note.", "Il brano finisce prima di questa nota."],
    ["The song has no video.", "Der Song hat kein Video.", "La canción no tiene vídeo.", "La chanson n’a pas de vidéo.", "Il brano non ha un video."],
    ["Nothing was sung yet.", "Es wurde noch nichts gesungen.", "Aún no se ha cantado nada.", "Rien n’a encore été chanté.", "Non è stato ancora cantato nulla."],
    ["Line {line}: {problem}", "Zeile {line}: {problem}", "Frase {line}: {problem}", "Phrase {line} : {problem}", "Frase {line}: {problem}"],
    ["Line {line}, note {note}: {problem}", "Zeile {line}, Note {note}: {problem}", "Frase {line}, nota {note}: {problem}", "Phrase {line}, note {note} : {problem}", "Frase {line}, nota {note}: {problem}"],
    ["Part {part}, line {line}: {problem}", "Stimme {part}, Zeile {line}: {problem}", "Voz {part}, frase {line}: {problem}", "Voix {part}, phrase {line} : {problem}", "Voce {part}, frase {line}: {problem}"],
    ["Part {part}, line {line}, note {note}: {problem}", "Stimme {part}, Zeile {line}, Note {note}: {problem}", "Voz {part}, frase {line}, nota {note}: {problem}", "Voix {part}, phrase {line}, note {note} : {problem}", "Voce {part}, frase {line}, nota {note}: {problem}"],
    ["There are no notes.", "Es gibt keine Noten.", "No hay notas.", "Il n’y a pas de notes.", "Non ci sono note."],
    ["The line has no notes.", "Die Zeile hat keine Noten.", "La frase no tiene notas.", "La phrase n’a pas de notes.", "La frase non ha note."],
    ["The line starts before the line before it ends.", "Die Zeile beginnt, bevor die vorige zu Ende ist.", "La frase empieza antes de que termine la anterior.", "La phrase commence avant la fin de la précédente.", "La frase inizia prima che finisca la precedente."],
    ["The note starts too early.", "Die Note beginnt zu früh.", "La nota empieza demasiado pronto.", "La note commence trop tôt.", "La nota inizia troppo presto."],
    ["The length is negative.", "Die Länge ist negativ.", "La duración es negativa.", "La durée est négative.", "La durata è negativa."],
    ["The note has no length.", "Die Note hat keine Länge.", "La nota no tiene duración.", "La note n’a pas de durée.", "La nota non ha durata."],
    ["The note lasts into the next one.", "Die Note reicht in die nächste hinein.", "La nota se solapa con la siguiente.", "La note déborde sur la suivante.", "La nota si sovrappone alla successiva."],
    ["No note starts where the medley starts.", "Wo das Medley anfängt, beginnt keine Note.", "Ninguna nota empieza donde empieza el medley.", "Aucune note ne commence au début du medley.", "Nessuna nota inizia dove inizia il medley."],
    ["No note ends where the medley ends.", "Wo das Medley aufhört, endet keine Note.", "Ninguna nota termina donde termina el medley.", "Aucune note ne se termine à la fin du medley.", "Nessuna nota finisce dove finisce il medley."],
    ["This key always has the same meaning.", "Diese Taste hat immer dieselbe Bedeutung.", "Esta tecla siempre tiene la misma función.", "Cette touche garde toujours la même fonction.", "Questo tasto ha sempre la stessa funzione."],
    ["The song list needs this key.", "Die Songliste braucht diese Taste.", "La lista de canciones necesita esta tecla.", "La liste des chansons a besoin de cette touche.", "Questo tasto serve all’elenco dei brani."],
    ["The editor needs a key to open it.", "Der Editor braucht eine Taste zum Öffnen.", "Hace falta una tecla para abrir el editor.", "Il faut une touche pour ouvrir l’éditeur.", "Serve un tasto per aprire l’editor."],
    ["Part {n}", "Stimme {n}", "Voz {n}", "Voix {n}", "Voce {n}"],
    ["Tab = swap parts", "Tab = Stimmen tauschen", "Tab = intercambiar las voces", "Tab = échanger les voix", "Tab = scambia le voci"],
    ["Tab = change part", "Tab = Stimme wechseln", "Tab = pasar a la otra voz", "Tab = passer à l’autre voix", "Tab = passa all’altra voce"],
    ["1-{n} = change one part", "1–{n} = einzeln wechseln", "1–{n} = cambio individual", "1–{n} = changement individuel", "1–{n} = cambio individuale"],
    ["Space = pause", "Leertaste = Pause", "Espacio = pausa", "Espace = pause", "Spazio = pausa"],
    ["Space = continue", "Leertaste = weiter", "Espacio = continuar", "Espace = reprendre", "Spazio = riprendi"],
    ["Not saved", "Ungespeichert", "Sin guardar", "Non enregistré", "Non salvato"],
    ["Cannot be saved", "Nicht speicherbar", "No se puede guardar", "Non enregistrable", "Non salvabile"],
    ["Start", "Start", "Inicio", "Début", "Inizio"],
    ["Text", "Text", "Texto", "Texte", "Testo"],
    ["Golden note", "Goldene Note", "Nota dorada", "Note dorée", "Nota dorata"],
    ["Freestyle", "Freestyle", "Freestyle", "Freestyle", "Freestyle"],
    ["Rap", "Rap", "Rap", "Rap", "Rap"],
    ["Golden rap", "Goldener Rap", "Rap dorado", "Rap doré", "Rap dorato"],
    ["Preview starts", "Anfang der Vorschau", "Inicio vista previa", "Début de l’extrait", "Inizio anteprima"],
    ["Medley starts", "Anfang des Medleys", "Inicio del medley", "Début du medley", "Inizio medley"],
    ["Medley ends", "Ende des Medleys", "Final del medley", "Fin du medley", "Fine medley"],
    ["Line break", "Zeilenwechsel", "Cambio de frase", "Saut de phrase", "Cambio frase"],
    ["Line {n}/{total}", "Zeile {n}/{total}", "Frase {n}/{total}", "Phrase {n}/{total}", "Frase {n}/{total}"],
    ["Note {n}/{total}", "Note {n}/{total}", "Nota {n}/{total}", "Note {n}/{total}", "Nota {n}/{total}"],
    ["{key} = {does}", "{key} = {does}", "{key} = {does}", "{key} = {does}", "{key} = {does}"],
    ["text", "Text", "texto", "texte", "testo"],
    ["back", "zurück", "volver", "retour", "indietro"],
    ["Type the text   ←/→ = other note   Enter = done", "Text eintippen   ←/→ = andere Note   Enter = fertig", "Escribe el texto   ←/→ = otra nota   Intro = listo", "Saisis le texte   ←/→ = autre note   Entrée = terminer", "Scrivi il testo   ←/→ = altra nota   Invio = fine"],
    ["Type the BPM   Enter = done   Esc = cancel", "BPM eintippen   Enter = fertig   Esc = abbrechen", "Escribe los BPM   Intro = listo   Esc = cancelar", "Saisis le BPM   Entrée = terminer   Échap = annuler", "Scrivi i BPM   Invio = fine   Esc = annulla"],
    ["Ctrl", "Strg", "Ctrl", "Ctrl", "Ctrl"],
    ["Cmd", "Cmd", "Cmd", "Cmd", "Cmd"],
    ["Alt", "Alt", "Alt", "Alt", "Alt"],
    ["Shift", "Umschalt", "Mayús", "Maj", "Maiusc"],
    ["Esc", "Esc", "Esc", "Échap", "Esc"],
    ["Home", "Pos1", "Inicio", "Début", "Home"],
    ["End", "Ende", "Fin", "Fin", "Fine"],
    ["PageUp", "Bild ↑", "RePág", "Page↑", "Pag↑"],
    ["PageDown", "Bild ↓", "AvPág", "Page↓", "Pag↓"],
    ["Insert", "Einfg", "Insert", "Inser", "Ins"],
    ["Delete", "Entf", "Supr", "Suppr", "Canc"],
    ["Backspace", "Rücktaste", "Retroceso", "Retour arr.", "Backspace"],
    ["Enter", "Enter", "Intro", "Entrée", "Invio"],
    ["Space", "Leertaste", "Espacio", "Espace", "Spazio"],
    ["Tab", "Tab", "Tab", "Tab", "Tab"],
    ["The song was not saved.", "Der Song wurde nicht gespeichert.", "No se ha guardado la canción.", "La chanson n’a pas été enregistrée.", "Il brano non è stato salvato."],
    ["Your changed keys could not be read. The usual ones work.", "Deine geänderten Tasten sind nicht lesbar. Es gelten die üblichen.", "No se pudieron leer tus atajos modificados. Se usan los habituales.", "Tes raccourcis modifiés sont illisibles. Les raccourcis habituels s’appliquent.", "Impossibile leggere le tue scorciatoie modificate. Valgono quelle abituali."],
    ["Changes cannot be saved. {reason}", "Änderungen lassen sich nicht speichern. {reason}", "Los cambios no se pueden guardar. {reason}", "Les modifications ne peuvent pas être enregistrées. {reason}", "Le modifiche non possono essere salvate. {reason}"],
    ["Not saved. {reason}", "Nicht gespeichert. {reason}", "No se ha guardado. {reason}", "Non enregistré. {reason}", "Non salvato. {reason}"],
    ["Another program has changed the file.", "Ein anderes Programm hat die Datei geändert.", "Otro programa ha modificado el archivo.", "Un autre programme a modifié le fichier.", "Un altro programma ha modificato il file."],
    ["The file is no longer there.", "Die Datei ist nicht mehr da.", "El archivo ya no existe.", "Le fichier n’existe plus.", "Il file non esiste più."],
    ["The folder of the song is no longer there.", "Der Ordner des Songs ist nicht mehr da.", "La carpeta de la canción ya no existe.", "Le dossier de la chanson n’existe plus.", "La cartella del brano non esiste più."],
    ["The file is write-protected.", "Die Datei ist schreibgeschützt.", "El archivo está protegido contra escritura.", "Le fichier est protégé en écriture.", "Il file è protetto da scrittura."],
    ["The folder of the song is write-protected.", "Der Ordner des Songs ist schreibgeschützt.", "La carpeta de la canción está protegida contra escritura.", "Le dossier de la chanson est protégé en écriture.", "La cartella del brano è protetta da scrittura."],
    ["The disk is full.", "Der Datenträger ist voll.", "El disco está lleno.", "Le disque est plein.", "Il disco è pieno."],
    ["The file name is too long for a backup copy.", "Der Dateiname ist zu lang für eine Sicherungskopie.", "El nombre del archivo es demasiado largo para una copia de seguridad.", "Le nom du fichier est trop long pour une copie de sauvegarde.", "Il nome del file è troppo lungo per una copia di backup."],
    ["There are unsaved changes from last time, but the file has changed since then. {key} brings them back.", "Vom letzten Mal gibt es ungespeicherte Änderungen, aber die Datei hat sich inzwischen geändert. {key} holt sie zurück.", "Hay cambios sin guardar de la última vez, pero el archivo se ha modificado desde entonces. {key} los recupera.", "Il reste des modifications non enregistrées de la dernière fois, mais le fichier a changé depuis. {key} les récupère.", "Ci sono modifiche non salvate dell’ultima volta, ma da allora il file è cambiato. {key} le recupera."],
    ["Saved, but the song list cannot use the song any more: {reason}", "Gespeichert, aber die Songliste kann den Song nicht mehr verwenden: {reason}", "Guardado, pero la lista de canciones ya no puede usar la canción: {reason}", "Enregistré, mais la liste des chansons ne peut plus utiliser cette chanson : {reason}", "Salvato, ma l’elenco dei brani non può più usare il brano: {reason}"],
    ["Your unsaved changes could not be put aside: {reason}", "Deine ungespeicherten Änderungen konnten nicht gesichert werden: {reason}", "No se pudieron poner a salvo tus cambios sin guardar: {reason}", "Impossible de mettre à l’abri tes modifications non enregistrées : {reason}", "Impossibile mettere al sicuro le tue modifiche non salvate: {reason}"],
    ["Leave the editor?", "Editor verlassen?", "¿Salir del editor?", "Quitter l’éditeur ?", "Uscire dall’editor?"],
    ["There are unsaved changes. They are offered again when you open the song the next time.", "Es gibt ungespeicherte Änderungen. Beim nächsten Öffnen des Songs werden sie dir wieder angeboten.", "Hay cambios sin guardar. Podrás recuperarlos la próxima vez que abras la canción.", "Il y a des modifications non enregistrées. Tu pourras les récupérer la prochaine fois que tu ouvriras la chanson.", "Ci sono modifiche non salvate. Potrai recuperarle la prossima volta che apri il brano."],
    ["There are unsaved changes. They will be lost.", "Es gibt ungespeicherte Änderungen. Sie gehen verloren.", "Hay cambios sin guardar. Se perderán.", "Il y a des modifications non enregistrées. Elles seront perdues.", "Ci sono modifiche non salvate. Andranno perse."],
    ["Overwrite the file?", "Datei überschreiben?", "¿Sobrescribir el archivo?", "Écraser le fichier ?", "Sovrascrivere il file?"],
    ["Overwrite", "Überschreiben", "Sobrescribir", "Écraser", "Sovrascrivi"],
    ["Another program has changed the file since you opened it. Its version is kept as a backup.", "Ein anderes Programm hat die Datei geändert, seit du sie geöffnet hast. Seine Fassung bleibt als Sicherungskopie erhalten.", "Otro programa ha modificado el archivo desde que lo abriste. Su versión se conservará como copia de seguridad.", "Un autre programme a modifié le fichier depuis que tu l’as ouvert. Sa version sera conservée comme copie de sauvegarde.", "Un altro programma ha modificato il file dopo che l’hai aperto. La sua versione resterà come copia di backup."],
    ["Another program has changed the file since you opened it. Its version will be lost, because the backup {name} is there already.", "Ein anderes Programm hat die Datei geändert, seit du sie geöffnet hast. Seine Fassung geht verloren, weil es die Sicherungskopie {name} schon gibt.", "Otro programa ha modificado el archivo desde que lo abriste. Su versión se perderá, porque la copia de seguridad {name} ya existe.", "Un autre programme a modifié le fichier depuis que tu l’as ouvert. Sa version sera perdue, car la copie de sauvegarde {name} existe déjà.", "Un altro programma ha modificato il file dopo che l’hai aperto. La sua versione andrà persa, perché la copia di backup {name} esiste già."],
    ["Write the file again?", "Datei neu schreiben?", "¿Crear de nuevo el archivo?", "Recréer le fichier ?", "Ricreare il file?"],
    ["Save", "Speichern", "Guardar", "Enregistrer", "Salva"],
    ["This song cannot be edited", "Dieser Song lässt sich nicht bearbeiten", "Esta canción no se puede editar", "Cette chanson ne peut pas être modifiée", "Questo brano non può essere modificato"],
    ["The file cannot be read: {reason}", "Die Datei lässt sich nicht lesen: {reason}", "El archivo no se puede leer: {reason}", "Le fichier ne peut pas être lu : {reason}", "Impossibile leggere il file: {reason}"],
    ["The file has no notes.", "Die Datei enthält keine Noten.", "El archivo no tiene notas.", "Le fichier ne contient pas de notes.", "Il file non contiene note."],
    ["Line {line} of the file has a beat with a fraction. Only whole beats can be edited.", "Zeile {line} der Datei hat einen Beat mit Nachkommastellen. Bearbeiten lassen sich nur ganze Beats.", "La línea {line} del archivo tiene un beat con decimales. Solo se pueden editar beats enteros.", "La ligne {line} du fichier contient un beat avec des décimales. Seuls les beats entiers peuvent être modifiés.", "La riga {line} del file contiene un beat con decimali. Si possono modificare solo beat interi."],
    ["Line {line} of the file is for a third part.", "Zeile {line} der Datei gehört zu einer dritten Stimme.", "La línea {line} del archivo es para una tercera voz.", "La ligne {line} du fichier est destinée à une troisième voix.", "La riga {line} del file è per una terza voce."],
    ["Line {line} of the file has a number that cannot be read.", "Zeile {line} der Datei hat eine Zahl, die sich nicht lesen lässt.", "La línea {line} del archivo tiene un número que no se puede leer.", "La ligne {line} du fichier contient un nombre illisible.", "La riga {line} del file contiene un numero illeggibile."],
    ["Shared average", "Gemeinsamer Durchschnitt", "Promedio conjunto", "Moyenne commune", "Media comune"],
    ["One record per song, in duets one per part. Who set the bar?", "Ein Rekord pro Song, in Duetten einer pro Stimme. Wer hat ihn aufgestellt?", "Un récord por canción; en los duetos, uno por voz. ¿Quién lo consiguió?", "Un record par chanson, un par voix dans les duos. Qui a placé la barre ?", "Un record per brano, nei duetti uno per voce. Chi lo ha stabilito?"],
    ["Personal bests by part and difficulty. Every voice can shine.", "Persönliche Bestleistungen je Stimme und Schwierigkeit. Jede Stimme zählt.", "Mejores marcas por voz y dificultad. Cada voz puede brillar.", "Records personnels par voix et difficulté. Chaque voix peut briller.", "Record personali per voce e difficoltà. Ogni voce può brillare."],
    ["←/→ = stop", "←/→ = Stopp", "←/→ = parar", "←/→ = arrêter", "←/→ = ferma"],
    ["There is no sound output. Check your loudspeakers or headphones.", "Es gibt keine Tonausgabe. Prüfe deine Lautsprecher oder Kopfhörer.", "No hay salida de sonido. Revisa tus altavoces o auriculares.", "Il n’y a pas de sortie audio. Vérifie tes haut-parleurs ou ton casque.", "Nessuna uscita audio. Controlla gli altoparlanti o le cuffie."],
    ["Commands and keys", "Befehle und Tasten", "Comandos y teclas", "Commandes et touches", "Comandi e tasti"],
    ["Keys that you have not pressed yet are named as on a US keyboard.", "Tasten, die du noch nicht gedrückt hast, heißen hier wie auf einer US-Tastatur.", "Las teclas que aún no has pulsado aparecen aquí como en un teclado estadounidense.", "Les touches que tu n’as pas encore utilisées sont nommées comme sur un clavier américain.", "I tasti che non hai ancora premuto sono indicati come su una tastiera americana."],
    ["No shortcut", "Kein Tastenkürzel", "Sin atajo", "Aucun raccourci", "Nessuna scorciatoia"],
    ["Press the new keys", "Drücke die neuen Tasten", "Pulsa las teclas nuevas", "Appuie sur les nouvelles touches", "Premi i nuovi tasti"],
    ["The new shortcut replaces the old one.", "Das neue Tastenkürzel ersetzt das alte.", "El nuevo atajo sustituye al anterior.", "Le nouveau raccourci remplace l’ancien.", "La nuova scorciatoia sostituisce la precedente."],
    ["The other shortcuts stay.", "Die anderen Tastenkürzel bleiben.", "Los demás atajos se mantienen.", "Les autres raccourcis restent.", "Le altre scorciatoie restano."],
    ["Nothing arrived? The system may use these keys itself. Try others.", "Nichts angekommen? Vielleicht benutzt das System diese Tasten selbst. Nimm andere.", "¿No ocurre nada? Quizá el propio sistema use esas teclas. Prueba con otras.", "Rien ne se passe ? Le système utilise peut-être déjà ces touches. Essaies-en d’autres.", "Non succede nulla? Forse è il sistema a usare questi tasti. Provane altri."],
    ["This key cannot be assigned.", "Diese Taste lässt sich nicht belegen.", "Esta tecla no se puede asignar.", "Cette touche ne peut pas être attribuée.", "Questo tasto non può essere assegnato."],
    ["{key} already has a command: {command}", "{key} ist schon belegt: {command}", "{key} ya está en uso: {command}", "{key} a déjà une fonction : {command}", "{key} è già in uso: {command}"],
    ["New shortcut: {key}.", "Neues Tastenkürzel: {key}.", "Nuevo atajo: {key}.", "Nouveau raccourci : {key}.", "Nuova scorciatoia: {key}."],
    ["Taken from: {command}", "Entfernt bei: {command}", "Quitado de: {command}", "Retiré de : {command}", "Tolta a: {command}"],
    ["Shortcut removed: {key}", "Tastenkürzel entfernt: {key}", "Atajo quitado: {key}", "Raccourci retiré : {key}", "Scorciatoia rimossa: {key}"],
    ["The command has no shortcut.", "Der Befehl hat kein Tastenkürzel.", "El comando no tiene atajo.", "La commande n’a pas de raccourci.", "Il comando non ha una scorciatoia."],
    ["The command has its original shortcut.", "Der Befehl hat wieder sein ursprüngliches Tastenkürzel.", "El comando vuelve a tener su atajo original.", "La commande a retrouvé son raccourci d’origine.", "Il comando ha di nuovo la sua scorciatoia originale."],
    ["All commands have their original shortcuts.", "Alle Befehle haben wieder ihre ursprünglichen Tastenkürzel.", "Todos los comandos vuelven a tener sus atajos originales.", "Toutes les commandes ont retrouvé leurs raccourcis d’origine.", "Tutti i comandi hanno di nuovo le loro scorciatoie originali."],
    ["Give all commands their original shortcuts again?", "Allen Befehlen wieder ihre ursprünglichen Tastenkürzel geben?", "¿Restablecer los atajos originales de todos los comandos?", "Rétablir les raccourcis d’origine de toutes les commandes ?", "Ripristinare le scorciatoie originali di tutti i comandi?"],
    ["The shortcuts could not be saved. {reason}", "Die Tastenkürzel konnten nicht gespeichert werden. {reason}", "No se pudieron guardar los atajos. {reason}", "Les raccourcis n’ont pas pu être enregistrés. {reason}", "Impossibile salvare le scorciatoie. {reason}"],
    ["On your keyboard these keys do something else: {command}", "Auf deiner Tastatur tun diese Tasten etwas anderes: {command}", "En tu teclado, estas teclas hacen otra cosa: {command}", "Sur ton clavier, ces touches font autre chose : {command}", "Sulla tua tastiera questi tasti fanno altro: {command}"],
    ["Your keyboard has no key for {key}.", "Deine Tastatur hat keine Taste für {key}.", "Tu teclado no tiene ninguna tecla para {key}.", "Ton clavier n’a pas de touche pour {key}.", "La tua tastiera non ha un tasto per {key}."],
    ["Original shortcut: {key}", "Ursprüngliches Tastenkürzel: {key}", "Atajo original: {key}", "Raccourci d’origine : {key}", "Scorciatoia originale: {key}"],
    ["Change", "Ändern", "Cambiar", "Modifier", "Cambia"],
    ["Add", "Hinzufügen", "Añadir", "Ajouter", "Aggiungi"],
    ["Remove", "Entfernen", "Quitar", "Retirer", "Rimuovi"],
    ["Reset", "Zurücksetzen", "Restablecer", "Réinitialiser", "Ripristina"],
    ["Reset all", "Alle zurücksetzen", "Restablecer todo", "Tout réinitialiser", "Ripristina tutto"],
    ["Close", "Schließen", "Cerrar", "Fermer", "Chiudi"],
    ["Take over", "Übernehmen", "Reasignar", "Réattribuer", "Riassegna"],
    ["Duets", "Duette", "Duetos", "Duos", "Duetti"],
    ["Your voice is being recorded   ←/→ = stop", "Deine Stimme wird aufgenommen   ←/→ = Stopp", "Grabando tu voz   ←/→ = parar", "Enregistrement de ta voix en cours   ←/→ = arrêter", "Registrazione della tua voce in corso   ←/→ = ferma"],
    ["{key} edit", "{key} bearbeiten", "{key} editar", "{key} modifier", "{key} modifica"],
    ["File saved. As a duet the song no longer appears in Challenge and Medley.", "Datei gespeichert. Als Duett erscheint der Song nicht mehr in Challenge und Medley.", "Archivo guardado. Al ser un dueto, la canción ya no aparece en Challenge ni en Medley.", "Fichier enregistré. Devenue un duo, la chanson n’apparaît plus dans Challenge ni Medley.", "File salvato. Essendo un duetto, il brano non compare più in Challenge e Medley."],
    ["File saved. The song is no longer a duet.", "Datei gespeichert. Der Song ist kein Duett mehr.", "Archivo guardado. La canción ya no es un dueto.", "Fichier enregistré. La chanson n’est plus un duo.", "File salvato. Il brano non è più un duetto."],
    ["Saved. As a duet the song no longer appears in Challenge and Medley. Mistakes in the notes: {n}. {first}", "Gespeichert. Als Duett erscheint der Song nicht mehr in Challenge und Medley. Fehler in den Noten: {n}. {first}", "Guardado. Al ser un dueto, la canción ya no aparece en Challenge ni en Medley. Errores en las notas: {n}. {first}", "Enregistré. Devenue un duo, la chanson n’apparaît plus dans Challenge ni Medley. Erreurs dans les notes : {n}. {first}", "Salvato. Essendo un duetto, il brano non compare più in Challenge e Medley. Errori nelle note: {n}. {first}"],
    ["The folder has more than one duet now. From the next start on, the song list shows only {file} of them.", "Der Ordner enthält jetzt mehrere Duette. Ab dem nächsten Start zeigt die Songliste davon nur noch {file}.", "Ahora la carpeta contiene varios duetos. Cuando reinicies el juego, la lista de canciones solo mostrará uno: {file}.", "Le dossier contient plusieurs duos. Au prochain démarrage, la liste n’en affichera qu’un : {file}.", "Ora la cartella contiene più di un duetto. Dal prossimo avvio l’elenco dei brani ne mostrerà solo uno: {file}."],
    ["The folder has more than one solo song now. From the next start on, the song list shows only {file} of them.", "Der Ordner enthält jetzt mehrere Solosongs. Ab dem nächsten Start zeigt die Songliste davon nur noch {file}.", "Ahora la carpeta contiene varias canciones a una voz. Cuando reinicies el juego, la lista de canciones solo mostrará una: {file}.", "Le dossier contient plusieurs chansons à une voix. Au prochain démarrage, la liste n’en affichera qu’une : {file}.", "Ora la cartella contiene più di un brano a una voce. Dal prossimo avvio l’elenco dei brani ne mostrerà solo uno: {file}."],
    ["The video cannot be played.", "Das Video lässt sich nicht abspielen.", "El vídeo no se puede reproducir.", "La vidéo ne peut pas être lue.", "Il video non può essere riprodotto."],
    ["{part}: {name}", "{part}: {name}", "{part}: {name}", "{part} : {name}", "{part}: {name}"],
    ["Time to the first note", "Zeit bis zur ersten Note", "Tiempo hasta la primera nota", "Temps avant la première note", "Tempo fino alla prima nota"],
    ["Applause between songs", "Applaus zwischen den Songs", "Aplausos entre canciones", "Applaudissements entre les chansons", "Applausi tra i brani"],
    ["On", "An", "Sí", "Oui", "Sì"],
    ["Off", "Aus", "No", "Non", "No"],
    ["Canti", "Canti", "Canti", "Canti", "Canti"],
    ["Everywhere", "Überall", "En todas partes", "Partout", "Ovunque"],
    ["Not while singing", "Nicht beim Singen", "No al cantar", "Pas pendant le chant", "Non mentre si canta"],
    ["Do you really want me to go?", "Soll ich wirklich gehen?", "¿De verdad quieres que me vaya?", "Tu veux vraiment que je parte ?", "Vuoi davvero che me ne vada?"],
    ["Stay!", "Bleib hier!", "¡Quédate!", "Reste !", "Resta!"],
    ["Only while singing", "Nur beim Singen", "Solo al cantar", "Seulement pendant le chant", "Solo mentre si canta"],
    ["Completely", "Ganz weg", "Del todo", "Complètement", "Del tutto"],
    ["The song brings the fire. You bring the voice.", "Das Lied bringt das Feuer. Du die Stimme.", "La canción pone el fuego. Tú, la voz.", "La chanson apporte le feu. Toi, la voix.", "Il brano porta il fuoco. Tu, la voce."],
    ["The microphone is ready. Are you?", "Das Mikrofon ist bereit. Du auch?", "El micrófono está listo. ¿Y tú?", "Le micro est prêt. Et toi ?", "Il microfono è pronto. E tu?"],
    ["Sad", "Traurig", "Triste", "Triste", "Triste"],
    ["Song selection", "Songauswahl", "Selección de canciones", "Choix des chansons", "Scelta dei brani"],
    ["Singing", "Singen", "Canto", "Chant", "Canto"],
    ["Notes and lyrics", "Noten und Text", "Notas y letra", "Notes et paroles", "Note e testo"],
    ["Sound", "Ton", "Sonido", "Son", "Audio"],
    ["Picture and video", "Bild und Video", "Imagen y vídeo", "Image et vidéo", "Immagine e video"],
    ["Ask before leaving", "Vor dem Verlassen fragen", "Preguntar antes de salir", "Demander avant de quitter", "Chiedi prima di uscire"],
    ["Start in full screen", "Im Vollbild starten", "Iniciar en pantalla completa", "Démarrer en plein écran", "Avvia a schermo intero"],
    ["Reset all settings", "Alle Einstellungen zurücksetzen", "Restablecer todos los ajustes", "Réinitialiser tous les paramètres", "Ripristina tutte le impostazioni"],
    ["Group songs by", "Songs gruppieren nach", "Agrupar canciones por", "Grouper les chansons par", "Raggruppa i brani per"],
    ["Order of the songs", "Reihenfolge der Songs", "Orden de las canciones", "Ordre des chansons", "Ordine dei brani"],
    ["Streak", "Trefferserie", "Racha", "Série", "Serie"],
    ["Applause", "Applaus", "Aplausos", "Applaudissements", "Applausi"],
    ["Assign and test microphones", "Mikrofone zuordnen und testen", "Asignar y probar micrófonos", "Attribuer et tester les micros", "Assegna e prova i microfoni"],
    ["Language of all texts in the game.", "Sprache aller Texte im Spiel.", "Idioma de todos los textos del juego.", "Langue de tous les textes du jeu.", "Lingua di tutti i testi del gioco."],
    ["Where the dragon Canti appears.", "Wo der Drache Canti auftaucht.", "Dónde aparece el dragón Canti.", "Où apparaît le dragon Canti.", "Dove appare il drago Canti."],
    ["Look at Canti from all sides and try his moves.", "Sieh dir Canti von allen Seiten an und probiere seine Bewegungen aus.", "Mira a Canti desde todos los lados y prueba sus movimientos.", "Regarde Canti sous tous les angles et essaie ses mouvements.", "Guarda Canti da ogni lato e prova i suoi movimenti."],
    ["Ask again before a song is left or the game is quit. A tournament always asks.", "Nachfragen, bevor ein Song abgebrochen oder das Spiel beendet wird. Ein Turnier fragt immer.", "Pregunta antes de dejar una canción o salir del juego. En un torneo se pregunta siempre.", "Demande confirmation avant de quitter une chanson ou le jeu. Dans un tournoi, c’est toujours le cas.", "Chiede conferma prima di lasciare un brano o uscire dal gioco. In un torneo la chiede sempre."],
    ["The game opens in full screen the next time it starts.", "Das Spiel öffnet sich beim nächsten Start im Vollbild.", "El juego se abrirá en pantalla completa la próxima vez que lo inicies.", "Le jeu s’ouvrira en plein écran au prochain démarrage.", "Il gioco si aprirà a schermo intero al prossimo avvio."],
    ["Everything on these pages goes back to how it was at first. Language, players, microphones, song folders and favorites stay.", "Alles auf diesen Seiten wird wieder wie am Anfang. Sprache, Spieler, Mikrofone, Songordner und Favoriten bleiben.", "Todo en estas páginas vuelve a estar como al principio. El idioma, los jugadores, los micrófonos, las carpetas de canciones y las canciones favoritas se mantienen.", "Tout sur ces pages redevient comme au début. La langue, les joueurs, les micros, les dossiers de chansons et les favoris restent.", "Tutto in queste pagine torna com’era all’inizio. Lingua, giocatori, microfoni, cartelle dei brani e brani preferiti restano."],
    ["What the groups in the song selection stand for. A song with two genres is in both groups.", "Wofür die Gruppen in der Songauswahl stehen. Ein Song mit zwei Genres ist in beiden Gruppen.", "Qué representan los grupos en la selección de canciones. Una canción con dos géneros está en ambos grupos.", "Ce que représentent les groupes dans le choix des chansons. Une chanson avec deux genres est dans les deux groupes.", "Che cosa rappresentano i gruppi nella scelta dei brani. Un brano con due generi è in entrambi i gruppi."],
    ["Order of the songs inside a group.", "Reihenfolge der Songs in einer Gruppe.", "Orden de las canciones dentro de un grupo.", "Ordre des chansons dans un groupe.", "Ordine dei brani all’interno di un gruppo."],
    ["What is shown while you sing. The key V changes it during a song.", "Was beim Singen zu sehen ist. Die Taste V ändert es während des Songs.", "Lo que se ve mientras cantas. La tecla V lo cambia durante una canción.", "Ce qui s’affiche pendant que tu chantes. La touche V le change pendant une chanson.", "Che cosa si vede mentre canti. Il tasto V lo cambia durante un brano."],
    ["Show how many notes in a row were hit, beside the notes and on the score cards.", "Zeigt neben den Noten und auf den Punktekarten, wie viele Noten in Folge getroffen wurden.", "Muestra cuántas notas seguidas se han acertado, junto a las notas y en las tarjetas de puntos.", "Affiche combien de notes de suite ont été réussies, à côté des notes et sur les cartes de score.", "Mostra quante note di fila sono riuscite, accanto alle note e sulle schede dei punti."],
    ["Larger lyrics can be read from farther away.", "Großer Text ist auch aus der Ferne lesbar.", "Una letra más grande se puede leer desde más lejos.", "Des paroles plus grandes se lisent de plus loin.", "Un testo più grande si legge da più lontano."],
    ["Volume of the short sounds in menus, countdown and results.", "Lautstärke der kurzen Töne in Menüs, Countdown und Ergebnissen.", "Volumen de los sonidos cortos en los menús, la cuenta atrás y los resultados.", "Volume des petits sons dans les menus, le compte à rebours et les résultats.", "Volume dei suoni brevi nei menu, nel conto alla rovescia e nei risultati."],
    ["Volume of the applause after every song of a medley. At 100% it is as loud as a song.", "Lautstärke des Applauses nach jedem Song eines Medleys. Bei 100 % ist er so laut wie ein Song.", "Volumen de los aplausos después de cada canción de un medley. Al 100 % suenan tan fuerte como una canción.", "Volume des applaudissements après chaque chanson d’un medley. À 100 %, ils sont aussi forts qu’une chanson.", "Volume degli applausi dopo ogni brano di un medley. Al 100% sono forti quanto un brano."],
    ["Volume of the song that plays in the video collage behind the menus.", "Lautstärke des Songs, der in der Video-Collage hinter den Menüs läuft.", "Volumen de la canción que suena en el collage de vídeos detrás de los menús.", "Volume de la chanson qui passe dans le collage vidéo derrière les menus.", "Volume del brano che suona nel collage video dietro i menu."],
    ["Colors, background and costume of the game.", "Farben, Hintergrund und Cantis Kostüm.", "Colores, fondo y traje de Canti.", "Couleurs, arrière-plan et costume de Canti.", "Colori, sfondo e costume di Canti."],
    ["How much moves on the screen. Reduced leaves out everything that is not needed.", "Wie viel sich auf dem Bildschirm bewegt. Reduziert lässt alles weg, was nicht nötig ist.", "Cuánto se mueve en la pantalla. Reducido quita todo lo que no es necesario.", "L’intensité des mouvements à l’écran. Réduit enlève tout ce qui n’est pas nécessaire.", "Quanto si muove sullo schermo. Ridotto toglie tutto ciò che non è necessario."],
    ["What moves behind the menus: an animation, or videos from your library.", "Was sich hinter den Menüs bewegt: eine Animation oder Videos aus deiner Bibliothek.", "Lo que se mueve detrás de los menús: una animación o vídeos de tu colección.", "Ce qui bouge derrière les menus : une animation ou des vidéos de ta collection.", "Che cosa si muove dietro i menu: un’animazione o i video della tua raccolta."],
    ["Number of videos in the collage.", "Anzahl der Videos in der Collage.", "Número de vídeos en el collage.", "Nombre de vidéos dans le collage.", "Numero di video nel collage."],
    ["How long one song of the collage stays in front.", "Wie lange ein Song der Collage im Vordergrund bleibt.", "Cuánto tiempo permanece en primer plano una canción del collage.", "Combien de temps une chanson du collage reste au premier plan.", "Per quanto tempo un brano del collage resta in primo piano."],
    ["Choose who sings into which microphone, and see whether it is heard.", "Lege fest, wer in welches Mikrofon singt, und sieh nach, ob es etwas hört.", "Elige quién canta en cada micrófono y comprueba si se le oye.", "Choisis qui chante dans quel micro et vérifie que le son arrive.", "Scegli chi canta in quale microfono e controlla se si sente."],
    ["How late a sung note arrives. If the voice is drawn behind the notes, raise it.", "Wie spät ein gesungener Ton ankommt. Erhöhe den Wert, wenn die Stimme hinter den Noten liegt.", "Cuánto tarda en llegar una nota cantada. Aumenta el valor si la voz aparece por detrás de las notas.", "Le retard avec lequel une note chantée arrive. Augmente la valeur si la voix apparaît derrière les notes.", "Con quanto ritardo arriva una nota cantata. Aumenta il valore se la voce appare indietro rispetto alle note."],
    ["Quieter sounds than this do not count as singing.", "Leisere Töne als dieser Wert zählen nicht als Gesang.", "Los sonidos más bajos que este valor no cuentan como canto.", "Les sons plus faibles que cette valeur ne comptent pas comme du chant.", "I suoni più deboli di questo valore non contano come canto."],
    ["How many seconds a medley plays before the first note of every song.", "Wie viele Sekunden ein Medley vor der ersten Note jedes Songs spielt.", "Cuántos segundos suena un medley antes de la primera nota de cada canción.", "Combien de secondes un medley joue avant la première note de chaque chanson.", "Quanti secondi suona un medley prima della prima nota di ogni brano."],
    ["Everything", "Alles", "Todo", "Tout", "Tutto"],
    ["Lyrics only", "Nur Text", "Solo la letra", "Paroles seules", "Solo il testo"],
    ["Retro", "Retro", "Retro", "Rétro", "Retrò"],
    ["Singing screen", "Singbildschirm", "Pantalla de canto", "Écran de chant", "Schermata di canto"],
    ["Retro shows one line at a time, as in the CMD version of UltraStar Deluxe.", "Retro zeigt immer nur eine Zeile, wie in der CMD-Version von UltraStar Deluxe.", "Retro muestra una sola línea cada vez, como en la versión CMD de UltraStar Deluxe.", "Rétro montre une ligne à la fois, comme dans la version CMD d’UltraStar Deluxe.", "Retrò mostra una riga alla volta, come nella versione CMD di UltraStar Deluxe."],
    ["Folder", "Ordner", "Carpeta", "Dossier", "Cartella"],
    ["Genre", "Genre", "Género", "Genre", "Genere"],
    ["Decade", "Jahrzehnt", "Década", "Décennie", "Decennio"],
    ["Edition", "Edition", "Edición", "Édition", "Edizione"],
    ["Letter", "Anfangsbuchstabe", "Inicial", "Initiale", "Iniziale"],
    ["Unknown", "Unbekannt", "Desconocido", "Inconnu", "Sconosciuto"],
    ["Reset this page", "Seite zurücksetzen", "Restablecer página", "Réinitialiser la page", "Ripristina pagina"],
    ["Reset all settings?", "Alle Einstellungen zurücksetzen?", "¿Restablecer todos los ajustes?", "Réinitialiser tous les paramètres ?", "Ripristinare tutte le impostazioni?"],
    ["Language, players, microphones, song folders and favorites stay.", "Sprache, Spieler, Mikrofone, Songordner und Favoriten bleiben.", "El idioma, los jugadores, los micrófonos, las carpetas de canciones y las canciones favoritas se mantienen.", "La langue, les joueurs, les micros, les dossiers de chansons et les favoris restent.", "Lingua, giocatori, microfoni, cartelle dei brani e brani preferiti restano."],
    ["Up/Down = choose   Left/Right = change   Del = reset   Esc = back", "Hoch/Runter = wählen   Links/Rechts = ändern   Entf = zurücksetzen   Esc = zurück", "↑/↓ = elegir   ←/→ = cambiar   Supr = restablecer   Esc = volver", "↑/↓ = choisir   ←/→ = modifier   Suppr = réinitialiser   Échap = retour", "↑/↓ = scegli   ←/→ = cambia   Canc = ripristina   Esc = indietro"],
    ["Up/Down = choose   Enter = open   Esc = back", "Hoch/Runter = wählen   Enter = öffnen   Esc = zurück", "↑/↓ = elegir   Intro = abrir   Esc = volver", "↑/↓ = choisir   Entrée = ouvrir   Échap = retour", "↑/↓ = scegli   Invio = apri   Esc = indietro"],
    ["Camera", "Kamera", "Cámara", "Caméra", "Fotocamera"],
    ["First camera", "Erste Kamera", "Primera cámara", "Première caméra", "Prima fotocamera"],
    ["Resolution", "Auflösung", "Resolución", "Résolution", "Risoluzione"],
    ["Mirror the picture", "Bild spiegeln", "Imagen en espejo", "Image en miroir", "Immagine a specchio"],
    ["Show without a video", "Bei Songs ohne Video zeigen", "Mostrar si no hay vídeo", "Afficher s’il n’y a pas de vidéo", "Mostra se manca il video"],
    ["The camera that shows the singers behind the notes. The key W switches it on and off during a song. Nothing is recorded.", "Die Kamera, die die Sänger hinter den Noten zeigt. Die Taste W schaltet sie im Song ein und aus. Nichts wird aufgezeichnet.", "La cámara que muestra a los cantantes detrás de las notas. La tecla W la enciende y la apaga durante una canción. No se graba nada.", "La caméra qui montre les chanteurs derrière les notes. La touche W l’active et la désactive pendant une chanson. Rien n’est enregistré.", "La fotocamera che mostra i cantanti dietro le note. Il tasto W la attiva e la disattiva durante un brano. Non viene registrato nulla."],
    ["Size of the camera picture. The camera uses the nearest size that it has.", "Größe des Kamerabilds. Die Kamera nimmt die nächste Größe, die sie hat.", "Tamaño de la imagen de la cámara. La cámara usa el tamaño más parecido que tenga.", "Taille de l’image de la caméra. La caméra utilise la taille la plus proche dont elle dispose.", "Dimensione dell’immagine della fotocamera. La fotocamera usa la dimensione più vicina tra quelle che ha."],
    ["Show the picture as in a mirror, with left and right swapped.", "Das Bild wie in einem Spiegel zeigen, links und rechts vertauscht.", "Muestra la imagen como en un espejo, con la izquierda y la derecha intercambiadas.", "Affiche l’image comme dans un miroir, avec la gauche et la droite inversées.", "Mostra l’immagine come in uno specchio, con sinistra e destra scambiate."],
    ["Switch the camera on by itself in songs that have no video.", "Die Kamera bei Songs ohne Video von selbst einschalten.", "Enciende la cámara automáticamente en las canciones que no tienen vídeo.", "Active la caméra automatiquement pour les chansons sans vidéo.", "Attiva automaticamente la fotocamera nei brani che non hanno un video."],
    ["The camera is starting", "Die Kamera startet", "La cámara se está iniciando", "La caméra démarre", "La fotocamera si sta avviando"],
    ["Your system asks whether the game may use the camera", "Dein System fragt, ob das Spiel die Kamera nutzen darf", "Tu sistema pregunta si el juego puede usar la cámara", "Ton système demande si le jeu peut utiliser la caméra", "Il sistema chiede se il gioco può usare la fotocamera"],
    ["The camera is not allowed. You can change that in the privacy settings of your system.", "Die Kamera ist nicht erlaubt. Das lässt sich in den Datenschutz-Einstellungen deines Systems ändern.", "La cámara no está permitida. Puedes cambiarlo en los ajustes de privacidad de tu sistema.", "La caméra n’est pas autorisée. Tu peux changer cela dans les réglages de confidentialité de ton système.", "La fotocamera non è consentita. Puoi cambiarlo nelle impostazioni di privacy del sistema."],
    ["The chosen camera is not connected.", "Die gewählte Kamera ist nicht angeschlossen.", "La cámara elegida no está conectada.", "La caméra choisie n’est pas connectée.", "La fotocamera scelta non è collegata."],
    ["No camera was found.", "Keine Kamera gefunden.", "No se encontró ninguna cámara.", "Aucune caméra trouvée.", "Nessuna fotocamera trovata."],
    ["The camera cannot be used. Perhaps another program is using it.", "Die Kamera lässt sich nicht nutzen. Vielleicht verwendet sie ein anderes Programm.", "No se puede usar la cámara. Quizá la esté usando otro programa.", "Impossible d’utiliser la caméra. Un autre programme l’utilise peut-être.", "Impossibile usare la fotocamera. Forse la sta usando un altro programma."],
    ["The camera sends no more pictures.", "Die Kamera sendet keine Bilder mehr.", "La cámara ya no envía imágenes.", "La caméra n’envoie plus d’images.", "La fotocamera non invia più immagini."],
    ["Note sheets", "Notenblatt", "Partitura", "Partition", "Spartito"],
    ["Shared", "Gemeinsam", "Compartida", "Commune", "Condiviso"],
    ["One per singer", "Je Spieler", "Una por jugador", "Une par joueur", "Uno per giocatore"],
    ["Note size", "Notengröße", "Tamaño de las notas", "Taille des notes", "Dimensione delle note"],
    ["Small", "Klein", "Pequeño", "Petite", "Piccola"],
    ["All singers share one sheet with notes, or everyone gets an own sheet.", "Alle singen auf einem gemeinsamen Notenblatt, oder jeder bekommt ein eigenes.", "Todos cantan con una misma partitura, o cada uno tiene la suya.", "Tout le monde chante sur une même partition, ou chacun a la sienne.", "Tutti cantano su uno stesso spartito, oppure ognuno ha il proprio."],
    ["Height of the notes and of the voices. It does not change what counts as a hit.", "Höhe der Noten und der Stimmen. Was als Treffer zählt, ändert sich dadurch nicht.", "Altura de las notas y de las voces. No cambia lo que cuenta como acierto.", "Hauteur des notes et des voix à l’écran. Ce qui compte comme réussi ne change pas.", "Altezza delle note e delle voci sullo schermo. Non cambia ciò che conta come nota riuscita."],
    ["Gamepad", "Gamepad", "Mando", "Manette", "Controller"],
    ["Use gamepads", "Gamepads verwenden", "Usar mandos", "Utiliser les manettes", "Usa i controller"],
    ["Button symbols", "Tastensymbole", "Símbolos de los botones", "Symboles des boutons", "Simboli dei pulsanti"],
    ["Swap confirm and back", "Bestätigen und Zurück tauschen", "Intercambiar confirmar y volver", "Inverser valider et retour", "Scambia conferma e indietro"],
    ["Stick sensitivity", "Empfindlichkeit der Sticks", "Sensibilidad de los sticks", "Sensibilité des sticks", "Sensibilità delle levette"],
    ["Automatic", "Automatisch", "Automático", "Automatique", "Automatico"],
    ["Play with a controller of an Xbox, a PlayStation or another maker.", "Bediene das Spiel mit einem Controller von Xbox, PlayStation oder einem anderen Hersteller.", "Juega con un mando de Xbox, de PlayStation o de otro fabricante.", "Joue avec une manette Xbox, PlayStation ou d’une autre marque.", "Gioca con un controller Xbox, PlayStation o di un altro produttore."],
    ["Which symbols the hints show. Automatic takes those of the controller that was used last.", "Welche Symbole in den Hinweisen stehen. Automatisch nimmt die des zuletzt benutzten Controllers.", "Qué símbolos aparecen en las indicaciones. Automático usa los del último mando utilizado.", "Les symboles affichés dans les indications. Automatique prend ceux de la dernière manette utilisée.", "Quali simboli appaiono nei suggerimenti. Automatico usa quelli dell’ultimo controller utilizzato."],
    ["The right button confirms and the lower one goes back, as on some consoles.", "Die rechte Taste bestätigt und die untere geht zurück, wie bei manchen Konsolen.", "El botón derecho confirma y el inferior vuelve atrás, como en algunas consolas.", "Le bouton de droite valide et celui du bas revient en arrière, comme sur certaines consoles.", "Il pulsante destro conferma e quello in basso torna indietro, come su alcune console."],
    ["The higher the number, the less the stick has to be pushed.", "Je höher die Zahl, desto weniger weit muss der Stick gedrückt werden.", "Cuanto más alto es el número, menos hay que mover el stick.", "Plus le nombre est élevé, moins il faut pousser le stick.", "Più alto è il numero, meno bisogna spingere la levetta."],
    ["Controller disconnected", "Controller getrennt", "Mando desconectado", "Manette déconnectée", "Controller scollegato"],
    ["Write", "Schreiben", "Escribir", "Écrire", "Scrivi"],
    ["Erase", "Löschen", "Borrar", "Effacer", "Cancella"],
    ["Capitals", "Großbuchstaben", "Mayúsculas", "Majuscules", "Maiuscole"],
    ["Letters", "Schrift", "Alfabeto", "Alphabet", "Alfabeto"],
    ["up to {n}", "bis zu {n}", "hasta {n}", "jusqu’à {n}", "fino a {n}"],
    ["Recording the voices", "Stimmen werden aufgenommen", "Grabando las voces", "Enregistrement des voix", "Registrazione delle voci"],
    ["Next line, new luck!", "Neue Zeile, neues Glück!", "¡Otra frase, otra oportunidad!", "Nouvelle phrase, nouvelle chance !", "Nuova frase, nuova occasione!"],
    ["Anti-talent", "Anti-Talent", "Antitalento", "Anti-talent", "Antitalento"],
    ["Shower singer", "Duschsänger", "Cantante de ducha", "Star de la douche", "Cantante da doccia"],
    ["Newcomer", "Newcomer", "Nueva promesa", "Jeune espoir", "Nuova promessa"],
    ["Lead vocalist", "Frontstimme", "Voz principal", "Voix principale", "Voce solista"],
    ["Chart topper", "Chartstürmer", "Número uno", "Numéro un", "Numero uno"],
    ["Superstar", "Superstar", "Superestrella", "Superstar", "Superstar"],
    ["Ultrastar", "Ultrastar", "Ultrastar", "Ultrastar", "Ultrastar"],
    ["The voice can only be removed from a stereo recording", "Die Stimme lässt sich nur aus einer Stereoaufnahme entfernen", "Solo se puede quitar la voz de una grabación en estéreo", "La voix ne peut être retirée que d’un enregistrement stéréo", "La voce si può rimuovere solo da una registrazione stereo"],
    ["Voice removed", "Gesang entfernt", "Voz quitada", "Voix retirée", "Voce rimossa"],
    ["With the voice", "Mit Gesang", "Con la voz", "Avec la voix", "Con la voce"],
    ["No video is shown", "Es läuft kein Video", "No se muestra ningún vídeo", "Aucune vidéo affichée", "Nessun video in corso"],
    ["Picture format", "Bildformat", "Formato de imagen", "Format d’image", "Formato immagine"],
    ["{n} pictures/s", "{n} Bilder/s", "{n} imágenes/s", "{n} images/s", "{n} immagini/s"],
    ["Saving the voices…", "Stimmen werden gespeichert…", "Guardando las voces…", "Sauvegarde des voix…", "Salvataggio delle voci…"],
    ["The voices could not be saved", "Die Stimmen konnten nicht gespeichert werden", "No se pudieron guardar las voces", "Les voix n’ont pas pu être sauvegardées", "Impossibile salvare le voci"],
    ["The voices can't be played", "Die Stimmen lassen sich nicht abspielen", "No se pueden reproducir las voces", "Impossible de lire les voix", "Impossibile riprodurre le voci"],
    ["Listen to the voices", "Stimmen anhören", "Escuchar las voces", "Écouter les voix", "Ascolta le voci"],
    ["Stop the voices", "Stimmen stoppen", "Parar las voces", "Arrêter les voix", "Ferma le voci"],
    ["Extra display", "Zusatzanzeige", "Indicador extra", "Indicateur en plus", "Indicatore extra"],
    ["Praise for lines", "Zeilenlob", "Elogios por frase", "Compliments par phrase", "Commenti alle frasi"],
    ["Effects", "Effekte", "Efectos", "Effets", "Effetti"],
    ["Time", "Zeit", "Tiempo", "Temps", "Tempo"],
    ["Titles for scores", "Titel für Punkte", "Títulos por puntuación", "Titres selon le score", "Titoli per i punteggi"],
    ["Lyric effect", "Texteffekt", "Efecto de la letra", "Effet des paroles", "Effetto del testo"],
    ["Golden syllables", "Goldene Silben", "Sílabas doradas", "Syllabes dorées", "Sillabe dorate"],
    ["Note names instead of words", "Notennamen statt Silben", "Nombres de notas en vez de letra", "Noms des notes au lieu des paroles", "Nomi delle note al posto del testo"],
    ["Sing together", "Gemeinsam singen", "Cantar juntos", "Chanter ensemble", "Canta insieme"],
    ["Song volume", "Songlautstärke", "Volumen de la canción", "Volume de la chanson", "Volume del brano"],
    ["Same loudness for all songs", "Songs angleichen", "Igualar volumen de canciones", "Égaliser le volume des chansons", "Uniforma il volume dei brani"],
    ["Clicks", "Klicks", "Clics", "Clics", "Clic"],
    ["Notes in the editor", "Noten im Editor", "Notas en el editor", "Notes dans l’éditeur", "Note nell’editor"],
    ["Piano", "Klavier", "Piano", "Piano", "Pianoforte"],
    ["Even tone", "Gleichmäßiger Ton", "Tono uniforme", "Son continu", "Suono costante"],
    ["Video", "Video", "Vídeo", "Vidéo", "Video"],
    ["Show frame rate", "Bildrate anzeigen", "Mostrar imágenes por segundo", "Afficher les images par seconde", "Mostra immagini al secondo"],
    ["Microphone gain", "Verstärkung", "Amplificación del micro", "Amplification du micro", "Amplificazione microfono"],
    ["Record the voices", "Stimmen aufnehmen", "Grabar las voces", "Enregistrer les voix", "Registra le voci"],
    ["Rating bar", "Bewertungsbalken", "Barra de valoración", "Barre d’évaluation", "Barra di valutazione"],
    ["Microphone", "Mikrofonsignal", "Señal del micro", "Signal du micro", "Segnale microfono"],
    ["Possible points", "Erreichbare Punkte", "Puntos posibles", "Points possibles", "Punti possibili"],
    ["Good lines", "Nur gute", "Solo las buenas", "Les bonnes", "Solo quelle buone"],
    ["All lines", "Alle", "Todas", "Toutes", "Tutte"],
    ["Time left", "Verbleibend", "Restante", "Restant", "Rimanente"],
    ["Slide", "Gleiten", "Deslizar", "Glisser", "Scorri"],
    ["Simple", "Einfach", "Simple", "Simple", "Semplice"],
    ["Zoom", "Zoom", "Zoom", "Zoom", "Zoom"],
    ["Ball", "Ball", "Bola", "Balle", "Pallina"],
    ["European", "Europäisch", "Europeo", "Européen", "Europeo"],
    ["American", "Amerikanisch", "Americano", "Américain", "Americano"],
    ["Japanese", "Japanisch", "Japonés", "Japonais", "Giapponese"],
    ["Start of notes", "Notenanfang", "Inicio de las notas", "Début des notes", "Inizio delle note"],
    ["Beat", "Takt", "Pulso", "Pulsation", "Battito"],
    ["Notes and beat", "Noten und Takt", "Notas y pulso", "Notes et pulsation", "Note e battito"],
    ["Full size", "Voll", "Completo", "Entière", "Intero"],
    ["Half size", "Halb", "Mitad", "Moitié", "Metà"],
    ["Song selection only", "Nur in der Songauswahl", "Solo al elegir canción", "Seulement au choix des chansons", "Solo nella scelta dei brani"],
    ["Fill", "Füllen", "Rellenar", "Remplir", "Riempi"],
    ["Stretch", "Strecken", "Estirar", "Étirer", "Estendi"],
    ["Bars", "Balken", "Bandas", "Bandes", "Bande"],
    ["What a score card shows beside the points: a bar for the last lines, the sound of the microphone, or the points that are still possible.", "Was die Punktekarte neben den Punkten zeigt: einen Balken für die letzten Zeilen, das Signal des Mikrofons oder die noch erreichbaren Punkte.", "Lo que muestra una tarjeta de puntos junto a los puntos: una barra para las últimas frases, la señal del micrófono o los puntos que aún son posibles.", "Ce qu’une carte de score montre à côté des points : une barre pour les dernières phrases, le signal du micro ou les points encore possibles.", "Che cosa mostra una scheda dei punti accanto ai punti: una barra per le ultime frasi, il segnale del microfono o i punti ancora possibili."],
    ["Which lines get a word when they are over: the good ones, all of them, or none.", "Welche Zeilen am Ende einen Kommentar bekommen: nur gute, alle oder keine.", "Qué frases reciben un comentario al terminar: solo las buenas, todas o ninguna.", "Quelles phrases reçoivent un commentaire à la fin : seulement les bonnes, toutes ou aucune.", "Quali frasi ricevono un commento alla fine: solo quelle buone, tutte o nessuna."],
    ["Sparks, rings, flying points and light that follows the beat while you sing.", "Funken, Ringe, fliegende Punkte und Licht im Takt, während du singst.", "Chispas, anillos, puntos que vuelan y luz al ritmo de la música mientras cantas.", "Des étincelles, des anneaux, des points qui volent et de la lumière en rythme pendant que tu chantes.", "Scintille, anelli, punti che volano e luce a ritmo di musica mentre canti."],
    ["What stands at the right end of the time bar: the length of the song, or the time that is left.", "Was rechts am Zeitbalken steht: die Länge des Songs oder die verbleibende Zeit.", "Lo que aparece a la derecha de la barra de tiempo: la duración de la canción o el tiempo restante.", "Ce qui s’affiche à droite de la barre de temps : la durée de la chanson ou le temps restant.", "Che cosa appare a destra della barra del tempo: la durata del brano o il tempo rimanente."],
    ["The results give every score a title, from Anti-talent to Ultrastar.", "Das Ergebnis gibt jeder Punktzahl einen Titel, von Anti-Talent bis Ultrastar.", "Los resultados dan un título a cada puntuación, de Antitalento a Ultrastar.", "Les résultats donnent un titre à chaque score, d’Anti-talent à Ultrastar.", "I risultati danno un titolo a ogni punteggio, da Antitalento a Ultrastar."],
    ["How a syllable shows that it is being sung: the color slides, it changes at once, the syllable zooms, or a ball jumps along.", "Woran man die gesungene Silbe erkennt: Die Farbe gleitet, sie wechselt sofort, die Silbe zoomt, oder ein Ball springt mit.", "Cómo se ve qué sílaba se canta: el color se desliza, cambia de golpe, la sílaba se amplía o una bola va saltando.", "Comment repérer la syllabe chantée : la couleur glisse, elle change d’un coup, la syllabe grossit ou une balle saute de l’une à l’autre.", "Come si riconosce la sillaba cantata: il colore scorre, cambia di colpo, la sillaba si ingrandisce o una pallina la segue saltando."],
    ["Mark the syllables whose notes count twice.", "Silben markieren, deren Noten doppelt zählen.", "Marca las sílabas cuyas notas cuentan el doble.", "Marque les syllabes dont les notes comptent double.", "Evidenzia le sillabe le cui note valgono doppio."],
    ["Sing do re mi: the lyrics name the notes. European ends with si, American with ti, Japanese with shi.", "Do re mi singen: Der Text nennt die Noten. Europäisch endet mit si, amerikanisch mit ti, japanisch mit shi.", "Canta do re mi: la letra nombra las notas. Europeo termina en si, americano en ti y japonés en shi.", "Chante do ré mi : les paroles nomment les notes. Européen finit par si, américain par ti, japonais par shi.", "Canta do re mi: il testo dice i nomi delle note. Europeo finisce con si, americano con ti, giapponese con shi."],
    ["The level for everybody without a level of their own. The key D changes it during a song.", "Die Stufe für alle ohne eigene Stufe. Die Taste D ändert sie während eines Songs.", "El nivel para quienes no tienen uno propio. La tecla D lo cambia durante una canción.", "Le niveau de ceux qui n’ont pas de niveau personnel. La touche D le change pendant une chanson.", "Il livello per chi non ne ha uno proprio. Il tasto D lo cambia durante un brano."],
    ["1000 of the 10,000 points are for well sung lines. Without them the notes alone count, and no score becomes a record.", "1000 der 10.000 Punkte gibt es für gut gesungene Zeilen. Ohne sie zählen nur die Noten, und kein Ergebnis wird ein Rekord.", "1000 de los 10 000 puntos son para las frases bien cantadas. Sin ellos solo cuentan las notas y ninguna puntuación será récord.", "1000 des 10 000 points récompensent les phrases bien chantées. Sans eux, seules les notes comptent et aucun score ne devient un record.", "1000 dei 10 000 punti sono per le frasi cantate bene. Senza questi punti contano solo le note e nessun punteggio diventa un record."],
    ["All singers share the average of their points. No score becomes a record, and a challenge ignores it.", "Alle teilen sich den Durchschnitt ihrer Punkte. Kein Ergebnis wird ein Rekord, und in einer Challenge gilt es nicht.", "Todos comparten el promedio de sus puntos. Ninguna puntuación será récord, y en un Challenge no se aplica.", "Tout le monde partage la moyenne des points. Aucun score ne devient un record, et un Challenge n’en tient pas compte.", "Tutti condividono la media dei loro punti. Nessun punteggio diventa un record, e in un Challenge non vale."],
    ["Volume of the song while you sing. Page Up and Page Down change it during a song.", "Lautstärke des Songs beim Singen. Bild ↑ und Bild ↓ ändern sie während eines Songs.", "Volumen de la canción mientras cantas. RePág y AvPág lo cambian durante una canción.", "Volume de la chanson pendant que tu chantes. Page↑ et Page↓ le changent pendant une chanson.", "Volume del brano mentre canti. Pag↑ e Pag↓ lo cambiano durante un brano."],
    ["Bring quiet and loud recordings to a similar volume. It applies to the next song that is loaded.", "Leise und laute Aufnahmen auf eine ähnliche Lautstärke bringen. Gilt ab dem nächsten geladenen Song.", "Da un volumen parecido a las grabaciones que suenan bajo y a las que suenan alto. Se aplica a partir de la próxima canción que se cargue.", "Donne un volume proche aux enregistrements faibles et forts. S’applique à partir de la prochaine chanson chargée.", "Porta le registrazioni deboli e quelle forti a un volume simile. Vale dal prossimo brano caricato."],
    ["Clicks help with the rhythm. They come from the loudspeakers only; with loud ones the microphone may hear them.", "Klicks helfen beim Rhythmus. Sie kommen nur aus den Lautsprechern; sind die laut, kann das Mikrofon sie hören.", "Los clics ayudan con el ritmo. Solo salen por los altavoces; si están muy altos, el micrófono puede oírlos.", "Les clics aident à suivre le rythme. Ils ne sortent que des haut-parleurs ; s’ils sont forts, le micro peut les entendre.", "I clic aiutano con il ritmo. Escono solo dagli altoparlanti; se il volume è alto, il microfono può sentirli."],
    ["How notes sound in the song editor. A piano dies away, the even tone stays until the end of the note.", "Wie Noten im Song-Editor klingen. Das Klavier verklingt, der gleichmäßige Ton bleibt bis zum Ende der Note.", "Cómo suenan las notas en el editor de canciones. El piano se apaga, el tono uniforme dura hasta el final de la nota.", "Le son des notes dans l’éditeur de chansons. Le piano s’éteint peu à peu, le son continu dure jusqu’à la fin de la note.", "Come suonano le note nell’editor delle canzoni. Il pianoforte si spegne, il suono costante dura fino alla fine della nota."],
    ["Where videos play: full size, half size in the middle, only in the song selection, or not at all.", "Wo Videos laufen: in voller Größe, halb so groß in der Mitte, nur in der Songauswahl oder gar nicht.", "Dónde se ven los vídeos: a tamaño completo, a la mitad en el centro, solo al elegir canción o en ningún sitio.", "Où passent les vidéos : en taille entière, en demi-taille au milieu, seulement au choix des chansons ou nulle part.", "Dove si vedono i video: a dimensione intera, a metà al centro, solo nella scelta dei brani o da nessuna parte."],
    ["How a video of another shape fills the picture. The key A changes it for one song, and the game remembers that.", "Wie ein Video mit anderer Form das Bild füllt. Die Taste A ändert es für einen Song, und das Spiel merkt sich das.", "Cómo llena la imagen un vídeo con otras proporciones. La tecla A lo cambia para una canción, y el juego lo recuerda.", "Comment une vidéo d’un autre format remplit l’image. La touche A le change pour une chanson, et le jeu s’en souvient.", "Come un video con proporzioni diverse riempie l’immagine. Il tasto A lo cambia per un brano, e il gioco se lo ricorda."],
    ["Show in the corner how many pictures per second are drawn.", "In der Ecke zeigen, wie viele Bilder pro Sekunde gezeichnet werden.", "Muestra en la esquina cuántas imágenes se dibujan por segundo.", "Affiche dans le coin combien d’images sont dessinées par seconde.", "Mostra nell’angolo quante immagini vengono disegnate al secondo."],
    ["Make all microphones louder for the game. Too much of it lets it hear the room.", "Alle Mikrofone für das Spiel lauter machen. Zu viel davon, und es hört den Raum mit.", "Sube el volumen de todos los micrófonos para el juego. Si es demasiado, también se oye la sala.", "Rend tous les micros plus forts pour le jeu. Si c’est trop, il entend aussi la pièce.", "Alza il volume di tutti i microfoni per il gioco. Se è troppo, si sente anche la stanza."],
    ["Keep what everybody sings as a file, in the folder Dracanto of your music. The screen says so while it runs.", "Was alle singen als Datei behalten, im Ordner Dracanto deiner Musik. Der Bildschirm zeigt an, solange es läuft.", "Guarda lo que cantan todos en un archivo, en la carpeta Dracanto de tu música. La pantalla lo indica mientras se graba.", "Garde ce que chacun chante dans un fichier, dans le dossier Dracanto de ta musique. L’écran l’indique pendant l’enregistrement.", "Conserva in un file ciò che cantano tutti, nella cartella Dracanto della tua musica. Lo schermo lo segnala durante la registrazione."],
    ["Help", "Hilfe", "Ayuda", "Aide", "Guida"],
    ["Key", "Taste", "Tecla", "Touche", "Tasto"],
    ["Effect", "Wirkung", "Efecto", "Effet", "Effetto"],
    ["Keys at a glance", "Tasten im Überblick", "Resumen de teclas", "Les touches en un coup d’œil", "Panoramica dei tasti"],
    ["Up/Down = scroll   Left/Right = page   Tab = link   Esc = back   F1 = close", "Hoch/Runter = rollen   Links/Rechts = Seite   Tab = Link   Esc = zurück   F1 = schließen", "↑/↓ = desplazar   ←/→ = página   Tab = enlace   Esc = volver   F1 = cerrar", "↑/↓ = défiler   ←/→ = page   Tab = lien   Échap = retour   F1 = fermer", "↑/↓ = scorri   ←/→ = pagina   Tab = link   Esc = indietro   F1 = chiudi"],
    ["Esc = back", "Esc = zurück", "Esc = volver", "Échap = retour", "Esc = indietro"],
    ["Countdown of a duet", "Countdown eines Duetts", "Cuenta atrás de un dueto", "Compte à rebours d’un duo", "Conto alla rovescia di un duetto"],
    ["Results", "Ergebnisse", "Resultados", "Résultats", "Risultati"],
    ["Song editor", "Song-Editor", "Editor de canciones", "Éditeur de chansons", "Editor dei brani"],
    ["Move the selection", "Auswahl bewegen", "Mover la selección", "Déplacer la sélection", "Sposta la selezione"],
    ["Choose", "Auswählen", "Elegir", "Choisir", "Scegli"],
    ["Help for this screen", "Hilfe zu dieser Seite", "Ayuda sobre esta pantalla", "Aide sur cet écran", "Guida a questa schermata"],
    ["Full screen on or off", "Vollbild ein oder aus", "Activar o desactivar la pantalla completa", "Activer ou désactiver le plein écran", "Attiva o disattiva lo schermo intero"],
    ["Change the number of players, after Enter", "Spieleranzahl ändern, nach Enter", "Cambiar el número de jugadores, después de Intro", "Changer le nombre de joueurs, après Entrée", "Cambia il numero di giocatori, dopo Invio"],
    ["Change the difficulty", "Schwierigkeit ändern", "Cambiar la dificultad", "Changer la difficulté", "Cambia la difficoltà"],
    ["Choose a profile", "Profil wählen", "Elegir un perfil", "Choisir un profil", "Scegli un profilo"],
    ["Play as a guest", "Als Gast singen", "Cantar como invitado", "Chanter en invité", "Canta come ospite"],
    ["Previous or next page", "Vorherige oder nächste Seite", "Página anterior o siguiente", "Page précédente ou suivante", "Pagina precedente o successiva"],
    ["Browse through the songs", "Durch die Songs blättern", "Explorar las canciones", "Parcourir les chansons", "Sfoglia i brani"],
    ["Change the group", "Gruppe wechseln", "Cambiar de grupo", "Changer de groupe", "Cambia gruppo"],
    ["Previous or next letter", "Vorheriger oder nächster Buchstabe", "Letra inicial anterior o siguiente", "Initiale précédente ou suivante", "Iniziale precedente o successiva"],
    ["First or last song", "Erster oder letzter Song", "Primera o última canción", "Première ou dernière chanson", "Primo o ultimo brano"],
    ["Search in titles, artists and lyrics", "In Titeln, Interpreten und Liedtexten suchen", "Buscar en títulos, artistas y letras", "Chercher dans les titres, les artistes et les paroles", "Cerca in titoli, artisti e testi"],
    ["Random song", "Zufälliger Song", "Canción aleatoria", "Chanson au hasard", "Brano casuale"],
    ["Favorite on or off", "Favorit ein oder aus", "Añadir a favoritas o quitar", "Ajouter aux favoris ou retirer", "Aggiungi ai preferiti o togli"],
    ["Change what the groups stand for", "Ändern, wofür die Gruppen stehen", "Cambiar lo que representan los grupos", "Changer ce que représentent les groupes", "Cambia ciò che rappresentano i gruppi"],
    ["Change the order", "Reihenfolge ändern", "Cambiar el orden", "Changer l’ordre", "Cambia l’ordine"],
    ["Edit the song", "Song bearbeiten", "Editar la canción", "Modifier la chanson", "Modifica il brano"],
    ["All singers change to the other part", "Alle wechseln die Stimme", "Todos pasan a la otra voz", "Tout le monde passe à l’autre voix", "Tutti passano all’altra voce"],
    ["This singer changes to the other part", "Dieser Spieler wechselt die Stimme", "Este jugador pasa a la otra voz", "Ce joueur passe à l’autre voix", "Questo giocatore passa all’altra voce"],
    ["Stop the countdown or let it go on", "Countdown anhalten oder weiterlaufen lassen", "Parar la cuenta atrás o dejar que siga", "Arrêter le compte à rebours ou le laisser continuer", "Ferma il conto alla rovescia o fallo continuare"],
    ["Pause or continue", "Pause oder weiter", "Pausar o continuar", "Mettre en pause ou reprendre", "Metti in pausa o riprendi"],
    ["Skip a long break or the end", "Lange Pause oder das Ende überspringen", "Saltar una pausa larga o el final", "Passer une longue pause ou la fin", "Salta una lunga pausa o la fine"],
    ["Change the view", "Ansicht wechseln", "Cambiar la vista", "Changer la vue", "Cambia la vista"],
    ["Hide notes, points, lyrics and time, one after the other", "Noten, Punkte, Text und Zeit nacheinander ausblenden", "Ocultar notas, puntos, letra y tiempo, uno tras otro", "Masquer les notes, les points, les paroles et le temps, l’un après l’autre", "Nascondi note, punti, testo e tempo, uno dopo l’altro"],
    ["Hide or show the lyrics", "Text ausblenden oder zeigen", "Ocultar o mostrar la letra", "Masquer ou afficher les paroles", "Nascondi o mostra il testo"],
    ["Leave the song", "Song verlassen", "Dejar la canción", "Quitter la chanson", "Lascia il brano"],
    ["Start again, during a pause", "Neu anfangen, in der Pause", "Empezar de nuevo, durante la pausa", "Recommencer, pendant la pause", "Ricomincia, durante la pausa"],
    ["Answer a question with yes or no", "Eine Frage mit Ja oder Nein beantworten", "Responder sí o no a una pregunta", "Répondre à une question par oui ou par non", "Rispondi sì o no a una domanda"],
    ["Show everything at once", "Alles auf einmal zeigen", "Mostrar todo de una vez", "Tout afficher d’un coup", "Mostra tutto subito"],
    ["Sing again", "Noch einmal singen", "Cantar otra vez", "Chanter encore une fois", "Canta di nuovo"],
    ["Measure", "Messen", "Medir", "Mesurer", "Misura"],
    ["Twelve tones show how late this microphone hears the loudspeakers. Hold it as if you were singing, and be quiet.", "Zwölf Töne zeigen, wie spät dieses Mikrofon die Lautsprecher hört. Halte es wie beim Singen und sei leise.", "Doce tonos muestran con cuánto retraso oye este micro los altavoces. Sujétalo como si cantaras y guarda silencio.", "Douze sons montrent avec quel retard ce micro entend les haut-parleurs. Tiens-le comme pour chanter et ne fais pas de bruit.", "Dodici suoni mostrano con quanto ritardo questo microfono sente gli altoparlanti. Tienilo come per cantare e fai silenzio."],
    ["Measuring … Please be quiet.", "Messung läuft … Bitte leise sein.", "Midiendo… Silencio, por favor.", "Mesure en cours… Silence, s’il te plaît.", "Misurazione in corso… Silenzio, per favore."],
    ["The mic delay is now {new} ms. Before, it was {old} ms.", "Die Mikrofonverzögerung ist jetzt {new} ms. Vorher waren es {old} ms.", "El retardo del micro es ahora de {new} ms. Antes era de {old} ms.", "Le retard du micro est maintenant de {new} ms. Avant, il était de {old} ms.", "Il ritardo microfono ora è di {new} ms. Prima era di {old} ms."],
    ["Heard {n} of {all} tones. Turn up the volume or hold the microphone closer to the loudspeakers.", "{n} von {all} Tönen gehört. Mach lauter oder halte das Mikrofon näher an die Lautsprecher.", "Se han oído {n} de {all} tonos. Sube el volumen o acerca el micro a los altavoces.", "{n} sons entendus sur {all}. Monte le volume ou rapproche le micro des haut-parleurs.", "Sentiti {n} suoni su {all}. Alza il volume o avvicina il microfono agli altoparlanti."],
    ["The tones arrived too unevenly. Please measure again.", "Die Töne kamen zu ungleichmäßig an. Bitte miss noch einmal.", "Los tonos han llegado de forma muy irregular. Vuelve a medir.", "Les sons sont arrivés trop irrégulièrement. Refais la mesure.", "I suoni sono arrivati in modo troppo irregolare. Ripeti la misurazione."],
    ["No sound comes out of the loudspeakers.", "Aus den Lautsprechern kommt kein Ton.", "No sale sonido de los altavoces.", "Aucun son ne sort des haut-parleurs.", "Dagli altoparlanti non esce alcun suono."],
    ["Measure the mic delay", "Mikrofonverzögerung messen", "Medir el retardo del micro", "Mesurer le retard du micro", "Misurare il ritardo microfono"],
    ["Accept the suggested mic delay", "Vorgeschlagene Mikrofonverzögerung übernehmen", "Aceptar el retardo del micro sugerido", "Accepter le retard du micro proposé", "Accetta il ritardo microfono suggerito"],
    ["Draw a song or use a joker", "Song ziehen oder Joker nutzen", "Sortear una canción o usar un comodín", "Tirer une chanson ou utiliser un joker", "Sorteggia un brano o usa un jolly"],
    ["Open, or sort by this column", "Öffnen, oder nach dieser Spalte sortieren", "Abrir u ordenar por esta columna", "Ouvrir, ou trier par cette colonne", "Apri, oppure ordina per questa colonna"],
    ["Show one player only", "Nur einen Spieler zeigen", "Mostrar solo un jugador", "Afficher un seul joueur", "Mostra solo un giocatore"],
    ["Continue without recording", "Ohne Aufzeichnung weitermachen", "Continuar sin registrar", "Continuer sans enregistrer", "Continua senza registrare"],
    ["Previous or next category", "Vorherige oder nächste Kategorie", "Categoría anterior o siguiente", "Catégorie précédente ou suivante", "Categoria precedente o successiva"],
    ["Change the value", "Wert ändern", "Cambiar el valor", "Modifier la valeur", "Cambia il valore"],
    ["Take the change back", "Änderung zurücknehmen", "Deshacer el cambio", "Annuler la modification", "Annulla la modifica"],
    ["Choose the player", "Spieler wählen", "Elegir al jugador", "Choisir le joueur", "Scegli il giocatore"],
    ["Choose the microphone", "Mikrofon wählen", "Elegir el micrófono", "Choisir le micro", "Scegli il microfono"],
    ["Next setting", "Nächste Einstellung", "Ajuste siguiente", "Réglage suivant", "Impostazione successiva"],
    ["Scroll", "Text rollen", "Desplazar el texto", "Faire défiler le texte", "Scorri il testo"],
    ["Next link or picture", "Nächster Link oder nächstes Bild", "Enlace o imagen siguiente", "Lien ou image suivants", "Link o immagine successivi"],
    ["Advanced", "Erweitert", "Avanzado", "Avancé", "Avanzate"],
    ["Top 8 after the song", "Top 8 nach dem Song", "Top 8 tras la canción", "Top 8 après la chanson", "Top 8 dopo il brano"],
    ["Hardware video decoding", "Videos per Hardware dekodieren", "Decodificar vídeo por hardware", "Décodage vidéo matériel", "Decodifica video hardware"],
    ["Folder for pictures and logs", "Ordner für Bilder und Protokolle", "Carpeta de imágenes y registros", "Dossier des images et journaux", "Cartella di immagini e registri"],
    ["Session log", "Sitzungsprotokoll", "Registro de la sesión", "Journal de la session", "Registro della sessione"],
    ["Show the best results of the song after the points. They can be opened with Page Down at any time.", "Nach den Punkten die besten Ergebnisse des Songs zeigen. Mit Bild ↓ lassen sie sich jederzeit öffnen.", "Muestra los mejores resultados de la canción después de los puntos. Con AvPág se pueden abrir en cualquier momento.", "Affiche les meilleurs résultats de la chanson après les points. Page↓ les ouvre à tout moment.", "Mostra i migliori risultati del brano dopo i punti. Con Pag↓ si possono aprire in qualsiasi momento."],
    ["The graphics chip decodes videos. Switch it off if videos flicker or stay black. It counts from the next video on.", "Der Grafikchip dekodiert Videos. Schalte es aus, wenn Videos flackern oder schwarz bleiben. Das gilt ab dem nächsten Video.", "El chip gráfico decodifica los vídeos. Desactívalo si los vídeos parpadean o se quedan en negro. Se aplica a partir del próximo vídeo.", "La puce graphique décode les vidéos. Désactive ce réglage si les vidéos clignotent ou restent noires. S’applique à partir de la prochaine vidéo.", "Il chip grafico decodifica i video. Disattiva questa opzione se i video sfarfallano o restano neri. Vale dal prossimo video."],
    ["For screenshots (F12), recordings and the session log. To choose another folder, drop it on this window.", "Für Bildschirmfotos (F12), Aufnahmen und das Sitzungsprotokoll. Ziehe einen anderen Ordner auf dieses Fenster, um ihn zu wählen.", "Para capturas de pantalla (F12), grabaciones y el registro de la sesión. Para elegir otra carpeta, arrástrala a esta ventana.", "Pour les captures d’écran (F12), les enregistrements et le journal de la session. Pour choisir un autre dossier, fais-le glisser sur cette fenêtre.", "Per le schermate (F12), le registrazioni e il registro della sessione. Per scegliere un’altra cartella, trascinala su questa finestra."],
    ["Write the songs, singers and points of this evening to a text file.", "Songs, Sänger und Punkte dieses Abends in eine Textdatei schreiben.", "Escribe las canciones, los jugadores y los puntos de esta noche en un archivo de texto.", "Écrit les chansons, les joueurs et les points de la soirée dans un fichier texte.", "Scrive i brani, i giocatori e i punti di questa serata in un file di testo."],
    ["Pictures", "Bilder", "Imágenes", "Images", "Immagini"],
    ["Desktop", "Schreibtisch", "Escritorio", "Bureau", "Scrivania"],
    ["Documents", "Dokumente", "Documentos", "Documents", "Documenti"],
    ["Top 3", "Top 3", "Top 3", "Top 3", "Top 3"],
    ["The best results", "Die besten Ergebnisse", "Los mejores resultados", "Les meilleurs résultats", "I migliori risultati"],
    ["Picture saved: {path}", "Bild gespeichert: {path}", "Imagen guardada: {path}", "Image enregistrée : {path}", "Immagine salvata: {path}"],
    ["The picture could not be saved.", "Das Bild konnte nicht gespeichert werden.", "No se pudo guardar la imagen.", "L’image n’a pas pu être enregistrée.", "Impossibile salvare l’immagine."],
    ["The session log could not be written.", "Das Sitzungsprotokoll konnte nicht geschrieben werden.", "No se pudo escribir el registro de la sesión.", "Le journal de la session n’a pas pu être écrit.", "Impossibile scrivere il registro della sessione."],
    ["Artists", "Interpreten", "Artistas", "Artistes", "Artisti"],
    ["With video", "Mit Video", "Con vídeo", "Avec vidéo", "Con video"],
    ["Most songs", "Meiste Songs", "Con más canciones", "Le plus de chansons", "Con più brani"],
    ["Best average", "Bester Durchschnitt", "Mejor promedio", "Meilleure moyenne", "Media migliore"],
    ["Whose songs you sing most.", "Wessen Songs ihr am meisten singt.", "Los artistas que más cantáis.", "Les artistes que vous chantez le plus.", "Gli artisti che cantate di più."],
    ["The average of all points, at every difficulty.", "Der Durchschnitt aller Punkte, auf jeder Schwierigkeit.", "El promedio de todos los puntos, en todas las dificultades.", "La moyenne de tous les points, toutes difficultés confondues.", "La media di tutti i punti, in ogni difficoltà."],
    ["Songs that are still waiting for a voice.", "Songs, die noch auf eine Stimme warten.", "Canciones que aún esperan una voz.", "Des chansons qui attendent encore une voix.", "Brani che aspettano ancora una voce."],
    ["Songs that bring their own picture.", "Songs, die ihr eigenes Bild mitbringen.", "Canciones que traen sus propias imágenes.", "Des chansons qui ont leurs propres images.", "Brani che portano le proprie immagini."],
    ["Check of the chart", "Prüfung des Songs", "Comprobación de la canción", "Vérification de la chanson", "Controllo del brano"],
    ["Loading…", "Wird geladen…", "Cargando…", "Chargement…", "Caricamento…"],
    ["Quality", "Qualität", "Calidad", "Qualité", "Qualità"],
    ["No mistakes in the notes", "Keine Fehler in den Noten", "Sin errores en las notas", "Pas d’erreurs dans les notes", "Nessun errore nelle note"],
    ["Fine beats (BPM)", "Feine Beats (BPM)", "Beats precisos (BPM)", "Beats précis (BPM)", "Beat precisi (BPM)"],
    ["Rests between notes", "Pausen zwischen den Noten", "Pausas entre las notas", "Pauses entre les notes", "Pause tra le note"],
    ["No jumps without a rest", "Keine Sprünge ohne Pause", "Ningún salto sin pausa", "Pas de sauts sans pause", "Nessun salto senza pausa"],
    ["Best results so far", "Beste Ergebnisse bisher", "Mejores resultados hasta ahora", "Meilleurs résultats jusqu’ici", "Migliori risultati finora"],
    ["Lines", "Zeilen", "Frases", "Phrases", "Frasi"],
    ["Notes without a rest", "Noten ohne Pause", "Notas sin pausa", "Notes sans pause", "Note senza pausa"],
    ["Jumps", "Sprünge", "Saltos", "Sauts", "Salti"],
    ["No mistakes were found.", "Es wurden keine Fehler gefunden.", "No se encontraron errores.", "Aucune erreur trouvée.", "Nessun errore trovato."],
    ["Missing tags: {tags}", "Fehlende Angaben: {tags}", "Etiquetas que faltan: {tags}", "Balises manquantes : {tags}", "Tag mancanti: {tags}"],
    ["Tags without a meaning: {tags}", "Angaben ohne Bedeutung: {tags}", "Etiquetas sin significado: {tags}", "Balises sans signification : {tags}", "Tag senza significato: {tags}"],
    ["{n} in all", "{n} insgesamt", "{n} en total", "{n} au total", "{n} in totale"],
    ["Open the song editor", "Song-Editor öffnen", "Abrir el editor de canciones", "Ouvrir l’éditeur de chansons", "Apri l’editor dei brani"],
    ["The chart could not be checked.", "Der Song konnte nicht geprüft werden.", "No se pudo comprobar la canción.", "La chanson n’a pas pu être vérifiée.", "Impossibile controllare il brano."],
    ["Song from a MIDI file", "Song aus einer MIDI-Datei", "Canción de un archivo MIDI", "Chanson depuis un fichier MIDI", "Brano da un file MIDI"],
    ["Reading the file…", "Datei wird gelesen…", "Leyendo el archivo…", "Lecture du fichier…", "Lettura del file…"],
    ["Reading the folder…", "Ordner wird gelesen…", "Leyendo la carpeta…", "Lecture du dossier…", "Lettura della cartella…"],
    ["This folder cannot be read.", "Dieser Ordner kann nicht gelesen werden.", "Esta carpeta no se puede leer.", "Ce dossier ne peut pas être lu.", "Impossibile leggere questa cartella."],
    ["There are no MIDI files and folders here.", "Hier gibt es keine MIDI-Dateien und Ordner.", "Aquí no hay archivos MIDI ni carpetas.", "Il n’y a ici ni fichiers MIDI ni dossiers.", "Qui non ci sono file MIDI né cartelle."],
    ["Enter = open   Backspace = folder above   Esc = back", "Enter = öffnen   Rücktaste = Ordner darüber   Esc = zurück", "Intro = abrir   Retroceso = carpeta superior   Esc = volver", "Entrée = ouvrir   Retour arr. = dossier parent   Échap = retour", "Invio = apri   Backspace = cartella superiore   Esc = indietro"],
    ["This is no MIDI file.", "Das ist keine MIDI-Datei.", "Esto no es un archivo MIDI.", "Ce n’est pas un fichier MIDI.", "Questo non è un file MIDI."],
    ["This kind of MIDI file holds separate pieces and cannot be used.", "Diese Art von MIDI-Datei enthält einzelne Stücke und kann nicht verwendet werden.", "Este tipo de archivo MIDI contiene piezas separadas y no se puede usar.", "Ce type de fichier MIDI contient des morceaux séparés et ne peut pas être utilisé.", "Questo tipo di file MIDI contiene pezzi separati e non può essere usato."],
    ["The MIDI file has neither notes nor lyrics.", "Die MIDI-Datei hat weder Noten noch Text.", "El archivo MIDI no tiene ni notas ni letra.", "Le fichier MIDI n’a ni notes ni paroles.", "Il file MIDI non ha né note né testo."],
    ["The MIDI file is too large.", "Die MIDI-Datei ist zu groß.", "El archivo MIDI es demasiado grande.", "Le fichier MIDI est trop volumineux.", "Il file MIDI è troppo grande."],
    ["The file is damaged. Only a part of it could be read.", "Die Datei ist beschädigt. Nur ein Teil davon konnte gelesen werden.", "El archivo está dañado. Solo se pudo leer una parte.", "Le fichier est endommagé. Seule une partie a pu être lue.", "Il file è danneggiato. È stato possibile leggerne solo una parte."],
    ["Sung lyrics", "Gesungener Text", "Letra cantada", "Paroles chantées", "Testo cantato"],
    ["Track {n}", "Spur {n}", "Pista {n}", "Piste {n}", "Traccia {n}"],
    ["Track", "Spur", "Pista", "Piste", "Traccia"],
    ["Channel {n}", "Kanal {n}", "Canal {n}", "Canal {n}", "Canale {n}"],
    ["Drums", "Schlagzeug", "Batería", "Batterie", "Batteria"],
    ["Play", "Abspielen", "Reproducir", "Écouter", "Riproduci"],
    ["Stop", "Stopp", "Parar", "Arrêter", "Ferma"],
    ["Play the melody", "Melodie abspielen", "Reproducir la melodía", "Écouter la mélodie", "Riproduci la melodia"],
    ["Save as a song", "Als Song speichern", "Guardar como canción", "Enregistrer comme chanson", "Salva come brano"],
    ["Choose the part with the melody.", "Wähle die Spur mit der Melodie.", "Elige la pista con la melodía.", "Choisis la piste avec la mélodie.", "Scegli la traccia con la melodia."],
    ["BPM {bpm} · GAP {gap} ms · lines: {lines} · notes: {notes}", "BPM {bpm} · GAP {gap} ms · Zeilen: {lines} · Noten: {notes}", "BPM {bpm} · GAP {gap} ms · frases: {lines} · notas: {notes}", "BPM {bpm} · GAP {gap} ms · phrases : {lines} · notes : {notes}", "BPM {bpm} · GAP {gap} ms · frasi: {lines} · note: {notes}"],
    ["notes without a syllable: {n}", "Noten ohne Silbe: {n}", "notas sin sílaba: {n}", "notes sans syllabe : {n}", "note senza sillaba: {n}"],
    ["syllables without a note: {n}", "Silben ohne Note: {n}", "sílabas sin nota: {n}", "syllabes sans note : {n}", "sillabe senza nota: {n}"],
    ["The song could not be saved: {reason}", "Der Song konnte nicht gespeichert werden: {reason}", "No se pudo guardar la canción: {reason}", "La chanson n’a pas pu être enregistrée : {reason}", "Impossibile salvare il brano: {reason}"],
    ["Saved: {path}. The song still needs its recording as {audio} in the same folder.", "Gespeichert: {path}. Der Song braucht noch seine Aufnahme als {audio} im selben Ordner.", "Guardado: {path}. A la canción aún le falta su grabación como {audio} en la misma carpeta.", "Enregistré : {path}. Il manque encore l’enregistrement de la chanson, sous le nom {audio} dans le même dossier.", "Salvato: {path}. Al brano manca ancora la registrazione, con il nome {audio} nella stessa cartella."],
    ["Saved: {path}. The song is in the song list now.", "Gespeichert: {path}. Der Song steht jetzt in der Songliste.", "Guardado: {path}. La canción ya está en la lista de canciones.", "Enregistré : {path}. La chanson est maintenant dans la liste des chansons.", "Salvato: {path}. Il brano è ora nell’elenco dei brani."],
    ["Saved: {path}. The song list shows it once its folder is in your song folder.", "Gespeichert: {path}. Die Songliste zeigt ihn, sobald sein Ordner in deinem Songordner liegt.", "Guardado: {path}. La lista de canciones la mostrará cuando su carpeta esté en tu carpeta de canciones.", "Enregistré : {path}. La liste des chansons l’affichera dès que son dossier sera dans ton dossier de chansons.", "Salvato: {path}. L’elenco dei brani lo mostrerà quando la sua cartella sarà nella tua cartella dei brani."],
    ["A song needs an artist and a title.", "Ein Song braucht einen Interpreten und einen Titel.", "Una canción necesita artista y título.", "Une chanson a besoin d’un artiste et d’un titre.", "Un brano ha bisogno di artista e titolo."],
    ["Duel", "Duell", "Duelo", "Duel", "Duello"],
    ["Goal", "Ziel", "Meta", "Objectif", "Obiettivo"],
    ["Lead", "Vorsprung", "Ventaja", "Avance", "Vantaggio"],
    ["Bar", "Balken", "Barra", "Barre", "Barra"],
    ["Balance", "Ausgleich", "Equilibrio", "Équilibre", "Equilibrio"],
    ["Special", "Besondere", "Especiales", "Spéciaux", "Speciali"],
    ["Blind", "Blind", "A ciegas", "À l’aveugle", "Alla cieca"],
    ["Unscored Battle", "Ohne Punktestand", "Sin marcador", "Sans score", "Senza punteggio"],
    ["Blind and unscored", "Blind ohne Punkte", "A ciegas y sin marcador", "À l’aveugle et sans score", "Alla cieca e senza punteggio"],
    ["First to 5000", "Wer hat zuerst 5000", "Carrera a 5000", "Premier à 5000", "Primo a 5000"],
    ["Blind to 5000", "Blind bis 5000", "A ciegas hasta 5000", "À l’aveugle jusqu’à 5000", "Alla cieca fino a 5000"],
    ["Unscored to 5000", "5000 ohne Punktestand", "Hasta 5000 sin marcador", "Jusqu’à 5000 sans score", "Fino a 5000 senza punteggio"],
    ["Secret 5000", "Geheime 5000", "5000 en secreto", "5000 en secret", "5000 in segreto"],
    ["At least 3500", "Mindestens 3500", "Mínimo 3500", "Au moins 3500", "Almeno 3500"],
    ["At least 5000", "Mindestens 5000", "Mínimo 5000", "Au moins 5000", "Almeno 5000"],
    ["At least 7500", "Mindestens 7500", "Mínimo 7500", "Au moins 7500", "Almeno 7500"],
    ["Reach 7000", "Erreiche 7000", "Llega a 7000", "Atteins 7000", "Raggiungi 7000"],
    ["At most 3000", "Höchstens 3000", "Máximo 3000", "Au plus 3000", "Al massimo 3000"],
    ["Lead by 500", "500 Vorsprung", "500 de ventaja", "500 d’avance", "500 di vantaggio"],
    ["Lead by 1000", "1000 Vorsprung", "1000 de ventaja", "1000 d’avance", "1000 di vantaggio"],
    ["Lead by 2000", "2000 Vorsprung", "2000 de ventaja", "2000 d’avance", "2000 di vantaggio"],
    ["Lead by 3000", "3000 Vorsprung", "3000 de ventaja", "3000 d’avance", "3000 di vantaggio"],
    ["Win by 500", "Sieg mit 500", "Ganar por 500", "Gagner de 500", "Vincere di 500"],
    ["1000 behind", "1000 Rückstand", "1000 de desventaja", "1000 de retard", "1000 di svantaggio"],
    ["Pitch Perfect", "Pitch Perfect", "Afinación perfecta", "Justesse parfaite", "Intonazione perfetta"],
    ["Battle Lines", "Battle Lines", "Battle Lines", "Battle Lines", "Battle Lines"],
    ["Line Bonus", "Zeilenbonus", "Bono de frase", "Bonus de phrase", "Bonus frase"],
    ["Line Points", "Zeilenpunkte", "Puntos de frase", "Points de phrase", "Punti frase"],
    ["Handicap 5000", "Handicap 5000", "Hándicap 5000", "Handicap 5000", "Handicap 5000"],
    ["Handicap 1000", "Handicap 1000", "Hándicap 1000", "Handicap 1000", "Handicap 1000"],
    ["Regulator", "Regulator", "Regulador", "Régulateur", "Regolatore"],
    ["Joker Bonus", "Jokerbonus", "Bono de comodín", "Bonus joker", "Bonus jolly"],
    ["Thousand Marks", "Tausendermarken", "Fichas de mil", "Jetons de mille", "Gettoni da mille"],
    ["Score Swap", "Punktetausch", "Intercambio de puntos", "Échange de points", "Scambio di punti"],
    ["Team Singing", "Teamsingen", "Canto en equipo", "Chant en équipe", "Canto di squadra"],
    ["Blind Medley", "Blindes Medley", "Medley a ciegas", "Medley à l’aveugle", "Medley alla cieca"],
    ["Unscored Medley", "Medley ohne Punktestand", "Medley sin marcador", "Medley sans score", "Medley senza punteggio"],
    ["Surprise Medley", "Überraschungsmedley", "Medley sorpresa", "Medley surprise", "Medley a sorpresa"],
    ["Blind Surprise Medley", "Blindes Überraschungsmedley", "Medley sorpresa a ciegas", "Medley surprise à l’aveugle", "Medley a sorpresa alla cieca"],
    ["The highest score wins.", "Die höchste Punktzahl gewinnt.", "Gana la puntuación más alta.", "Le meilleur score gagne.", "Vince il punteggio più alto."],
    ["You see no notes. The highest score wins.", "Du siehst keine Noten. Die höchste Punktzahl gewinnt.", "No ves las notas. Gana la puntuación más alta.", "Tu ne vois pas les notes. Le meilleur score gagne.", "Non vedi le note. Vince il punteggio più alto."],
    ["You see no scores until the end. The highest score wins.", "Du siehst bis zum Schluss keine Punkte. Die höchste Punktzahl gewinnt.", "No ves los puntos hasta el final. Gana la puntuación más alta.", "Tu ne vois pas les scores avant la fin. Le meilleur score gagne.", "Non vedi i punti fino alla fine. Vince il punteggio più alto."],
    ["You see neither notes nor scores. The highest score wins.", "Du siehst weder Noten noch Punkte. Die höchste Punktzahl gewinnt.", "No ves ni las notas ni los puntos. Gana la puntuación más alta.", "Tu ne vois ni les notes ni les scores. Le meilleur score gagne.", "Non vedi né le note né i punti. Vince il punteggio più alto."],
    ["Whoever has 5000 points first wins, and the song ends.", "Wer zuerst 5000 Punkte hat, gewinnt, und der Song endet.", "Gana quien llegue primero a 5000 puntos, y la canción termina.", "Le premier à 5000 points gagne, et la chanson s’arrête.", "Chi arriva per primo a 5000 punti vince, e il brano finisce."],
    ["You see no notes. Whoever has 5000 points first wins, and the song ends.", "Du siehst keine Noten. Wer zuerst 5000 Punkte hat, gewinnt, und der Song endet.", "No ves las notas. Gana quien llegue primero a 5000 puntos, y la canción termina.", "Tu ne vois pas les notes. Le premier à 5000 points gagne, et la chanson s’arrête.", "Non vedi le note. Chi arriva per primo a 5000 punti vince, e il brano finisce."],
    ["You see no scores. Whoever has 5000 points first wins, and the song ends.", "Du siehst keine Punkte. Wer zuerst 5000 Punkte hat, gewinnt, und der Song endet.", "No ves los puntos. Gana quien llegue primero a 5000 puntos, y la canción termina.", "Tu ne vois pas les scores. Le premier à 5000 points gagne, et la chanson s’arrête.", "Non vedi i punti. Chi arriva per primo a 5000 punti vince, e il brano finisce."],
    ["You see no scores and sing the whole song. Everybody with 5000 points or more wins.", "Du siehst keine Punkte und singst den ganzen Song. Alle mit mindestens 5000 Punkten gewinnen.", "No ves los puntos y cantas toda la canción. Ganan todos los que tengan 5000 puntos o más.", "Tu ne vois pas les scores et tu chantes toute la chanson. Tous ceux qui ont au moins 5000 points gagnent.", "Non vedi i punti e canti tutto il brano. Vincono tutti quelli con almeno 5000 punti."],
    ["The highest score wins, but only from 3500 points on.", "Die höchste Punktzahl gewinnt, aber erst ab 3500 Punkten.", "Gana la puntuación más alta, pero solo a partir de 3500 puntos.", "Le meilleur score gagne, mais seulement à partir de 3500 points.", "Vince il punteggio più alto, ma solo da 3500 punti in su."],
    ["The highest score wins, but only from 5000 points on.", "Die höchste Punktzahl gewinnt, aber erst ab 5000 Punkten.", "Gana la puntuación más alta, pero solo a partir de 5000 puntos.", "Le meilleur score gagne, mais seulement à partir de 5000 points.", "Vince il punteggio più alto, ma solo da 5000 punti in su."],
    ["The highest score wins, but only from 7500 points on.", "Die höchste Punktzahl gewinnt, aber erst ab 7500 Punkten.", "Gana la puntuación más alta, pero solo a partir de 7500 puntos.", "Le meilleur score gagne, mais seulement à partir de 7500 points.", "Vince il punteggio più alto, ma solo da 7500 punti in su."],
    ["Everybody with 7000 points or more wins.", "Alle mit mindestens 7000 Punkten gewinnen.", "Ganan todos los que tengan 7000 puntos o más.", "Tous ceux qui ont au moins 7000 points gagnent.", "Vincono tutti quelli con almeno 7000 punti."],
    ["You see no notes. The highest score wins, but with more than 3000 points you lose.", "Du siehst keine Noten. Die höchste Punktzahl gewinnt, aber mit mehr als 3000 Punkten verlierst du.", "No ves las notas. Gana la puntuación más alta, pero con más de 3000 puntos pierdes.", "Tu ne vois pas les notes. Le meilleur score gagne, mais avec plus de 3000 points, tu perds.", "Non vedi le note. Vince il punteggio più alto, ma con più di 3000 punti perdi."],
    ["The song ends when somebody leads by 500 points. Otherwise the highest score wins.", "Der Song endet, wenn jemand 500 Punkte Vorsprung hat. Sonst gewinnt die höchste Punktzahl.", "La canción termina cuando alguien tiene 500 puntos de ventaja. Si no, gana la puntuación más alta.", "La chanson s’arrête quand quelqu’un a 500 points d’avance. Sinon, le meilleur score gagne.", "Il brano finisce quando qualcuno ha 500 punti di vantaggio. Altrimenti vince il punteggio più alto."],
    ["The song ends when somebody leads by 1000 points. Otherwise the highest score wins.", "Der Song endet, wenn jemand 1000 Punkte Vorsprung hat. Sonst gewinnt die höchste Punktzahl.", "La canción termina cuando alguien tiene 1000 puntos de ventaja. Si no, gana la puntuación más alta.", "La chanson s’arrête quand quelqu’un a 1000 points d’avance. Sinon, le meilleur score gagne.", "Il brano finisce quando qualcuno ha 1000 punti di vantaggio. Altrimenti vince il punteggio più alto."],
    ["The song ends when somebody leads by 2000 points. Otherwise the highest score wins.", "Der Song endet, wenn jemand 2000 Punkte Vorsprung hat. Sonst gewinnt die höchste Punktzahl.", "La canción termina cuando alguien tiene 2000 puntos de ventaja. Si no, gana la puntuación más alta.", "La chanson s’arrête quand quelqu’un a 2000 points d’avance. Sinon, le meilleur score gagne.", "Il brano finisce quando qualcuno ha 2000 punti di vantaggio. Altrimenti vince il punteggio più alto."],
    ["The song ends when somebody leads by 3000 points. Otherwise the highest score wins.", "Der Song endet, wenn jemand 3000 Punkte Vorsprung hat. Sonst gewinnt die höchste Punktzahl.", "La canción termina cuando alguien tiene 3000 puntos de ventaja. Si no, gana la puntuación más alta.", "La chanson s’arrête quand quelqu’un a 3000 points d’avance. Sinon, le meilleur score gagne.", "Il brano finisce quando qualcuno ha 3000 punti di vantaggio. Altrimenti vince il punteggio più alto."],
    ["You win only if you lead by 500 points at the end of the song.", "Du gewinnst nur, wenn du am Ende des Songs 500 Punkte Vorsprung hast.", "Solo ganas si al final de la canción tienes 500 puntos de ventaja.", "Tu gagnes seulement si tu as 500 points d’avance à la fin de la chanson.", "Vinci solo se alla fine del brano hai 500 punti di vantaggio."],
    ["Whoever is more than 1000 points behind is out.", "Wer mehr als 1000 Punkte zurückliegt, ist raus.", "Quien vaya más de 1000 puntos por detrás queda fuera.", "Avec plus de 1000 points de retard, tu es éliminé.", "Chi è indietro di più di 1000 punti è fuori."],
    ["Good lines fill your bar. A full bar is one hit, and the bar starts again. The most hits win.", "Gute Zeilen füllen deinen Balken. Ein voller Balken ist ein Treffer, dann beginnt er von vorn. Die meisten Treffer gewinnen.", "Las frases bien cantadas llenan tu barra. Una barra llena es un acierto, y la barra vuelve a empezar. Gana quien tenga más aciertos.", "Les phrases bien chantées remplissent ta barre. Une barre pleine est une réussite, puis la barre repart de zéro. Le plus grand nombre de réussites gagne.", "Le frasi cantate bene riempiono la tua barra. Una barra piena è un centro, poi la barra ricomincia. Vince chi fa più centri."],
    ["Keep your bar above the mark, or you are out. The mark rises twice during the song.", "Halte deinen Balken über der Marke, sonst bist du raus. Die Marke steigt im Song zweimal.", "Mantén tu barra por encima de la marca o quedas fuera. La marca sube dos veces durante la canción.", "Garde ta barre au-dessus du repère, sinon tu es éliminé. Le repère monte deux fois pendant la chanson.", "Tieni la barra sopra il segno, altrimenti sei fuori. Il segno sale due volte durante il brano."],
    ["Good lines fill your bar. The song ends at a secret score, and the fuller bar wins.", "Gute Zeilen füllen deinen Balken. Der Song endet bei einer geheimen Punktzahl, und der vollere Balken gewinnt.", "Las frases bien cantadas llenan tu barra. La canción termina al llegar a una puntuación secreta y gana la barra más llena.", "Les phrases bien chantées remplissent ta barre. La chanson s’arrête à un score secret, et la barre la plus pleine gagne.", "Le frasi cantate bene riempiono la tua barra. Il brano finisce a un punteggio segreto e vince la barra più piena."],
    ["New points count only as much as your bar is full. The highest score wins.", "Neue Punkte zählen nur so viel, wie dein Balken voll ist. Die höchste Punktzahl gewinnt.", "Los puntos nuevos solo cuentan según lo llena que esté tu barra. Gana la puntuación más alta.", "Les nouveaux points ne comptent qu’à hauteur du remplissage de ta barre. Le meilleur score gagne.", "I nuovi punti contano solo in base a quanto è piena la tua barra. Vince il punteggio più alto."],
    ["Whoever has 5000 points first gets 10% less from then on. The highest score wins.", "Wer zuerst 5000 Punkte hat, bekommt ab dann 10 % weniger. Die höchste Punktzahl gewinnt.", "Quien llegue primero a 5000 puntos recibe un 10 % menos a partir de entonces. Gana la puntuación más alta.", "Le premier à 5000 points reçoit ensuite 10 % de moins. Le meilleur score gagne.", "Chi arriva per primo a 5000 punti riceve da lì in poi il 10% in meno. Vince il punteggio più alto."],
    ["Whoever leads by 1000 points gets 10% less from then on. The highest score wins.", "Wer 1000 Punkte Vorsprung hat, bekommt ab dann 10 % weniger. Die höchste Punktzahl gewinnt.", "Quien tenga 1000 puntos de ventaja recibe un 10 % menos a partir de entonces. Gana la puntuación más alta.", "Avec 1000 points d’avance, tu reçois ensuite 10 % de moins. Le meilleur score gagne.", "Chi ha 1000 punti di vantaggio riceve da lì in poi il 10% in meno. Vince il punteggio più alto."],
    ["The last one in the standings gets 10% more points. The highest score wins.", "Wer in der Tabelle Letzter ist, bekommt 10 % mehr Punkte. Die höchste Punktzahl gewinnt.", "Quien va último en la clasificación recibe un 10 % más de puntos. Gana la puntuación más alta.", "Le dernier du classement reçoit 10 % de points en plus. Le meilleur score gagne.", "Chi è ultimo in classifica riceve il 10% di punti in più. Vince il punteggio più alto."],
    ["With 4 or more jokers left you get 5% more points. The highest score wins.", "Mit 4 oder mehr übrigen Jokern bekommst du 5 % mehr Punkte. Die höchste Punktzahl gewinnt.", "Si te quedan 4 comodines o más, recibes un 5 % más de puntos. Gana la puntuación más alta.", "S’il te reste 4 jokers ou plus, tu reçois 5 % de points en plus. Le meilleur score gagne.", "Se ti restano 4 o più jolly, ricevi il 5% di punti in più. Vince il punteggio più alto."],
    ["Whoever reaches a new thousand first gets a mark. The most marks win.", "Wer einen neuen Tausender zuerst erreicht, bekommt eine Marke. Die meisten Marken gewinnen.", "Quien llegue primero a un nuevo millar recibe una ficha. Gana quien tenga más fichas.", "Le premier à atteindre un nouveau millier reçoit un jeton. Le plus grand nombre de jetons gagne.", "Chi raggiunge per primo un nuovo migliaio riceve un gettone. Vince chi ha più gettoni."],
    ["The scores change places now and then, and nobody knows when. The highest score wins.", "Ab und zu tauschen die Punkte ihre Plätze, und niemand weiß wann. Die höchste Punktzahl gewinnt.", "De vez en cuando, los puntos cambian de sitio y nadie sabe cuándo. Gana la puntuación más alta.", "De temps en temps, les scores changent de place, et personne ne sait quand. Le meilleur score gagne.", "Ogni tanto i punti si scambiano di posto, e nessuno sa quando. Vince il punteggio più alto."],
    ["Pass the microphone to the next one of your team after every 7 lines. The highest score wins.", "Gib das Mikrofon nach je 7 Zeilen an den Nächsten im Team weiter. Die höchste Punktzahl gewinnt.", "Pasa el micrófono al siguiente de tu equipo cada 7 frases. Gana la puntuación más alta.", "Passe le micro au suivant de ton équipe toutes les 7 phrases. Le meilleur score gagne.", "Passa il microfono al prossimo della tua squadra ogni 7 frasi. Vince il punteggio più alto."],
    ["Parts of 5 songs in a row. The highest score wins.", "Teile von 5 Songs hintereinander. Die höchste Punktzahl gewinnt.", "Partes de 5 canciones seguidas. Gana la puntuación más alta.", "Des extraits de 5 chansons à la suite. Le meilleur score gagne.", "Parti di 5 brani di fila. Vince il punteggio più alto."],
    ["Parts of 5 songs in a row, and you see no notes. The highest score wins.", "Teile von 5 Songs hintereinander, und du siehst keine Noten. Die höchste Punktzahl gewinnt.", "Partes de 5 canciones seguidas, y no ves las notas. Gana la puntuación más alta.", "Des extraits de 5 chansons à la suite, et tu ne vois pas les notes. Le meilleur score gagne.", "Parti di 5 brani di fila, e non vedi le note. Vince il punteggio più alto."],
    ["Parts of 5 songs in a row, and you see no scores. The highest score wins.", "Teile von 5 Songs hintereinander, und du siehst keine Punkte. Die höchste Punktzahl gewinnt.", "Partes de 5 canciones seguidas, y no ves los puntos. Gana la puntuación más alta.", "Des extraits de 5 chansons à la suite, et tu ne vois pas les scores. Le meilleur score gagne.", "Parti di 5 brani di fila, e non vedi i punti. Vince il punteggio più alto."],
    ["Parts of 5 songs in a row. You know only the first one. The highest score wins.", "Teile von 5 Songs hintereinander. Du kennst nur den ersten. Die höchste Punktzahl gewinnt.", "Partes de 5 canciones seguidas. Solo sabes cuál es la primera. Gana la puntuación más alta.", "Des extraits de 5 chansons à la suite. Seule la première est connue d’avance. Le meilleur score gagne.", "Parti di 5 brani di fila. Solo il primo è noto in anticipo. Vince il punteggio più alto."],
    ["Parts of 5 songs in a row. You know only the first one and see no notes. The highest score wins.", "Teile von 5 Songs hintereinander. Du kennst nur den ersten und siehst keine Noten. Die höchste Punktzahl gewinnt.", "Partes de 5 canciones seguidas. Solo sabes cuál es la primera y no ves las notas. Gana la puntuación más alta.", "Des extraits de 5 chansons à la suite. Seule la première est connue d’avance, et tu ne vois pas les notes. Le meilleur score gagne.", "Parti di 5 brani di fila. Solo il primo è noto in anticipo, e non vedi le note. Vince il punteggio più alto."],
    ["Choose modes", "Modi auswählen", "Elegir modos", "Choisir les modes", "Scegli modalità"],
    ["Handicap", "Handicap", "Hándicap", "Handicap", "Handicap"],
    ["Every round is a normal duel.", "Jede Runde ist ein normales Duell.", "Cada ronda es un duelo normal.", "Chaque manche est un duel normal.", "Ogni turno è un duello normale."],
    ["Every selected mode comes once before one comes again.", "Jeder ausgewählte Modus kommt einmal dran, bevor sich einer wiederholt.", "Cada modo elegido sale una vez antes de que se repita alguno.", "Chaque mode choisi passe une fois avant qu’un mode ne revienne.", "Ogni modalità scelta esce una volta prima che una si ripeta."],
    ["The songs that can be drawn: all, one folder or one playlist.", "Die Songs, die gezogen werden können: alle, ein Ordner oder eine Playlist.", "Las canciones que se pueden sortear: todas, una carpeta o una playlist.", "Les chansons qui peuvent être tirées : toutes, un dossier ou une playlist.", "I brani che si possono sorteggiare: tutti, una cartella o una playlist."],
    ["One difficulty for everybody.", "Eine Schwierigkeit für alle.", "Una dificultad para todos.", "Une seule difficulté pour tout le monde.", "Una sola difficoltà per tutti."],
    ["Whoever was better in the last 10 songs gets fewer points. It needs 4 results of everybody.", "Wer in den letzten 10 Songs besser war, bekommt weniger Punkte. Dafür braucht es 4 Ergebnisse von allen.", "Quien fue mejor en las últimas 10 canciones recibe menos puntos. Hacen falta 4 resultados de cada uno.", "Les meilleurs sur les 10 dernières chansons reçoivent moins de points. Il faut 4 résultats de chacun.", "Chi è stato migliore negli ultimi 10 brani riceve meno punti. Servono 4 risultati di ognuno."],
    ["Party", "Party", "Party", "Party", "Party"],
    ["Which team rocks the stage?", "Welches Team rockt die Bühne?", "¿Qué equipo arrasa en el escenario?", "Quelle équipe enflamme la scène ?", "Quale squadra infiamma il palco?"],
    ["Team {n}", "Team {n}", "Equipo {n}", "Équipe {n}", "Squadra {n}"],
    ["Teams", "Teams", "Equipos", "Équipes", "Squadre"],
    ["Shuffle teams", "Teams mischen", "Mezclar equipos", "Mélanger les équipes", "Mescola squadre"],
    ["Options", "Optionen", "Opciones", "Options", "Opzioni"],
    ["Modes: {n}", "Modi: {n}", "Modos: {n}", "Modes : {n}", "Modalità: {n}"],
    ["Normal duels", "Normale Duelle", "Duelos normales", "Duels normaux", "Duelli normali"],
    ["Modes of a party", "Modi der Party", "Modos de una Party", "Modes d’une Party", "Modalità di un Party"],
    ["{n} points", "{n} Punkte", "{n} puntos", "{n} points", "{n} punti"],
    ["1 point", "1 Punkt", "1 punto", "1 point", "1 punto"],
    ["Jokers: {n}", "Joker: {n}", "Comodines: {n}", "Jokers : {n}", "Jolly: {n}"],
    ["Surprise", "Überraschung", "Sorpresa", "Surprise", "Sorpresa"],
    ["{name} win!", "{name} gewinnen!", "¡Ganan {name}!", "{name} gagnent !", "Vincono {name}!"],
    ["{name} wins!", "{name} gewinnt!", "¡Gana {name}!", "{name} gagne !", "Vince {name}!"],
    ["Nobody wins!", "Niemand gewinnt!", "¡No gana nadie!", "Personne ne gagne !", "Non vince nessuno!"],
    ["Rounds won: {wins} · Jokers: {jokers}", "Gewonnene Runden: {wins} · Joker: {jokers}", "Rondas ganadas: {wins} · Comodines: {jokers}", "Manches gagnées : {wins} · Jokers : {jokers}", "Turni vinti: {wins} · Jolly: {jokers}"],
    ["Finish party", "Party beenden", "Finalizar Party", "Terminer la Party", "Termina Party"],
    ["Enter: continue · Esc: leave the party", "Enter: weiter · Esc: Party verlassen", "Intro: continuar · Esc: salir de la Party", "Entrée : continuer · Échap : quitter la Party", "Invio: continua · Esc: esci dal Party"],
    ["Hit!", "Treffer!", "¡Acierto!", "Réussi !", "Centro!"],
    ["New thousand!", "Neuer Tausender!", "¡Nuevo millar!", "Nouveau millier !", "Nuovo migliaio!"],
    ["Out", "Raus", "Fuera", "Éliminé", "Fuori"],
    ["10% less from now on", "Ab jetzt 10 % weniger", "Desde ahora, 10 % menos", "Désormais 10 % de moins", "D’ora in poi il 10% in meno"],
    ["The scores have changed places!", "Die Punkte haben die Plätze getauscht!", "¡Los puntos han cambiado de sitio!", "Les scores ont changé de place !", "I punti si sono scambiati di posto!"],
    ["The mark rises!", "Die Marke steigt!", "¡La marca sube!", "Le repère monte !", "Il segno sale!"],
    ["Next: {name} · {n}", "Als Nächstes: {name} · {n}", "Siguiente: {name} · {n}", "Suivant : {name} · {n}", "Prossimo: {name} · {n}"],
    ["Game modes", "Spielmodi", "Modos de juego", "Modes de jeu", "Modalità di gioco"],
    ["{n} of 35 selected", "{n} von 35 ausgewählt", "{n} de 35 elegidos", "{n} sur 35 choisis", "{n} di 35 scelte"],
    ["The 15 modes of the standard selection.", "Die 15 Modi der Standardauswahl.", "Los 15 modos de la selección estándar.", "Les 15 modes de la sélection standard.", "Le 15 modalità della selezione standard."],
    ["Every mode can be drawn.", "Jeder Modus kann gezogen werden.", "Se puede sortear cualquier modo.", "Tous les modes peuvent être tirés.", "Ogni modalità può essere sorteggiata."],
    ["Standard selection", "Standardauswahl", "Selección estándar", "Sélection standard", "Selezione standard"],
    ["Select all", "Alle auswählen", "Seleccionar todo", "Tout sélectionner", "Seleziona tutto"],
    ["Deselect all", "Alle abwählen", "Deseleccionar todo", "Tout désélectionner", "Deseleziona tutto"],
    ["Leave the party?", "Party verlassen?", "¿Salir de la Party?", "Quitter la Party ?", "Uscire dal Party?"],
    ["A party cannot be resumed. The songs that were sung stay in the statistics.", "Eine Party kann nicht fortgesetzt werden. Die gesungenen Songs bleiben in der Statistik.", "Una Party no se puede reanudar. Las canciones cantadas quedan en las estadísticas.", "Une Party ne peut pas reprendre. Les chansons chantées restent dans les statistiques.", "Un Party non può essere ripreso. I brani cantati restano nelle statistiche."],
    ["Hits: {n}", "Treffer: {n}", "Aciertos: {n}", "Réussites : {n}", "Centri: {n}"],
    ["Nobody wins this round.", "Niemand gewinnt diese Runde.", "Nadie gana esta ronda.", "Personne ne gagne cette manche.", "Nessuno vince questo turno."],
    ["Party and Challenge", "Party und Challenge", "Party y Challenge", "Party et Challenge", "Party e Challenge"],
    ["Modes of a Challenge", "Modi der Challenge", "Modos de un Challenge", "Modes d’un Challenge", "Modalità di un Challenge"],
    ["Share of normal duels", "Anteil normaler Duelle", "Proporción de duelos normales", "Part de duels normaux", "Quota di duelli normali"],
    ["Jokers per round", "Joker pro Runde", "Comodines por ronda", "Jokers par manche", "Jolly per turno"],
    ["Pairings", "Paarungen", "Emparejamientos", "Rencontres", "Abbinamenti"],
    ["Round left early", "Vorzeitig verlassene Runde", "Ronda abandonada", "Manche abandonnée", "Turno abbandonato"],
    ["Who wins a round", "Wer eine Runde gewinnt", "Quién gana una ronda", "Qui gagne une manche", "Chi vince un turno"],
    ["Which of the 35 modes can be drawn in a Challenge. Without any, all rounds are normal duels.", "Welche der 35 Modi in einer Challenge gezogen werden können. Ohne Modi sind alle Runden normale Duelle.", "Cuáles de los 35 modos se pueden sortear en un Challenge. Sin ninguno, todas las rondas son duelos normales.", "Lesquels des 35 modes peuvent être tirés dans un Challenge. Sans aucun, toutes les manches sont des duels normaux.", "Quali delle 35 modalità possono essere sorteggiate in un Challenge. Senza nessuna, tutti i turni sono duelli normali."],
    ["Which of the 35 modes can be drawn in a party. Without any, all rounds are normal duels.", "Welche der 35 Modi in einer Party gezogen werden können. Ohne Modi sind alle Runden normale Duelle.", "Cuáles de los 35 modos se pueden sortear en una Party. Sin ninguno, todas las rondas son duelos normales.", "Lesquels des 35 modes peuvent être tirés dans une Party. Sans aucun, toutes les manches sont des duels normaux.", "Quali delle 35 modalità possono essere sorteggiate in un Party. Senza nessuna, tutti i turni sono duelli normali."],
    ["How many of the rounds with modes are normal duels in spite of it.", "Wie viele der Runden mit Modi trotzdem normale Duelle sind.", "Cuántas de las rondas con modos son, aun así, duelos normales.", "Combien des manches avec modes sont malgré tout des duels normaux.", "Quanti dei turni con modalità sono comunque duelli normali."],
    ["How often another song can be drawn in one round of a Challenge.", "Wie oft in einer Runde der Challenge ein anderer Song gezogen werden kann.", "Cuántas veces se puede sortear otra canción en una ronda de un Challenge.", "Combien de fois une autre chanson peut être tirée dans une manche d’un Challenge.", "Quante volte si può sorteggiare un altro brano in un turno di un Challenge."],
    ["The fixed plan lets everybody sing against everybody. Drawn pairings are a surprise.", "Beim festen Plan singt jeder gegen jeden. Geloste Paarungen sind eine Überraschung.", "Con el plan fijo, todos cantan contra todos. Los emparejamientos por sorteo son una sorpresa.", "Avec l’ordre fixe, chacun chante contre tous les autres. Les rencontres tirées au sort sont une surprise.", "Con lo schema fisso tutti cantano contro tutti. Gli abbinamenti a sorteggio sono una sorpresa."],
    ["Sing a round again that was left before its end, or count the points up to then.", "Eine vorzeitig verlassene Runde wiederholen oder die Punkte bis dahin zählen.", "Repite una ronda que se dejó antes del final, o cuenta los puntos hasta ese momento.", "Fait rechanter une manche quittée avant la fin, ou compte les points obtenus jusque-là.", "Ripete un turno lasciato prima della fine, oppure conta i punti fino a quel momento."],
    ["The rule of the mode decides who wins, or always the higher score.", "Die Regel des Modus entscheidet, wer gewinnt, oder immer die höhere Punktzahl.", "La regla del modo decide quién gana, o siempre la puntuación más alta.", "La règle du mode décide qui gagne, ou toujours le meilleur score.", "Decide la regola della modalità chi vince, oppure sempre il punteggio più alto."],
    ["Drawn", "Gelost", "Por sorteo", "Tirage au sort", "A sorteggio"],
    ["Fixed plan", "Fester Plan", "Plan fijo", "Ordre fixe", "Schema fisso"],
    ["Counts", "Zählt", "Cuenta", "Compte", "Vale"],
    ["Higher score", "Höhere Punktzahl", "Puntuación más alta", "Meilleur score", "Punteggio più alto"],
    ["Rule of the mode", "Regel des Modus", "Regla del modo", "Règle du mode", "Regola della modalità"],
    ["Shuffle", "Zufallswiedergabe", "Reproducción aleatoria", "Lecture aléatoire", "Riproduzione casuale"],
    ["Search the lyrics, too", "Auch im Liedtext suchen", "Buscar también en la letra", "Chercher aussi dans les paroles", "Cerca anche nel testo"],
    ["Best results of a song", "Bestenliste am Song", "Mejores resultados de una canción", "Meilleurs résultats d’une chanson", "Migliori risultati di un brano"],
    ["Song counter", "Songzähler", "Contador de canciones", "Compteur de chansons", "Contatore dei brani"],
    ["Preview volume", "Lautstärke der Vorschau", "Volumen de la vista previa", "Volume de l’extrait", "Volume dell’anteprima"],
    ["Preview fade-in", "Einblenden der Vorschau", "Fundido de la vista previa", "Fondu de l’extrait", "Dissolvenza dell’anteprima"],
    ["Preview video", "Video der Vorschau", "Vídeo de la vista previa", "Vidéo de l’extrait", "Video dell’anteprima"],
    ["Song folders", "Songordner", "Carpetas de canciones", "Dossiers de chansons", "Cartelle dei brani"],
    ["All versions of a song", "Alle Fassungen eines Songs", "Todas las versiones de una canción", "Toutes les versions d’une chanson", "Tutte le versioni di un brano"],
    ["Skipped songs", "Übersprungene Songs", "Canciones omitidas", "Chansons ignorées", "Brani ignorati"],
    ["Only songs with medley tags", "Nur Songs mit Medley-Angaben", "Solo canciones con medley definido", "Seulement les medleys définis", "Solo brani con medley definito"],
    ["Without a key press, the song selection goes on to a random song after this time or when the song has ended.", "Ohne Tastendruck springt die Songauswahl nach dieser Zeit oder am Ende des Songs zu einem zufälligen Song.", "Si no pulsas ninguna tecla, la selección de canciones pasa a una canción aleatoria después de este tiempo o cuando termina la canción.", "Si aucune touche n’est utilisée, le choix des chansons passe à une chanson au hasard après ce temps ou à la fin de la chanson.", "Se non premi alcun tasto, la scelta dei brani passa a un brano casuale dopo questo tempo o alla fine del brano."],
    ["Typed text finds songs by their lyrics, not only by title and artist.", "Getippter Text findet Songs auch über ihren Liedtext, nicht nur über Titel und Interpret.", "El texto que escribes encuentra canciones también por su letra, no solo por título y artista.", "Le texte saisi trouve aussi les chansons par leurs paroles, pas seulement par le titre et l’artiste.", "Ciò che scrivi trova i brani anche in base al testo, non solo per titolo e artista."],
    ["What stands beside a song: its record and your best, the three best results, or the three best singers. Duets show the record of each part.", "Was neben einem Song steht: der Rekord und dein bestes Ergebnis, die drei besten Ergebnisse oder die drei besten Sänger. Duette zeigen den Rekord jeder Stimme.", "Lo que aparece junto a una canción: su récord y tu mejor resultado, los tres mejores resultados o los tres mejores jugadores. Los duetos muestran el récord de cada voz.", "Ce qui s’affiche à côté d’une chanson : son record et ton meilleur résultat, les trois meilleurs résultats ou les trois meilleurs joueurs. Les duos affichent le record de chaque voix.", "Che cosa appare accanto a un brano: il record e il tuo risultato migliore, i tre migliori risultati o i tre migliori giocatori. I duetti mostrano il record di ogni voce."],
    ["Show the place of the selected song and the number of songs in the group.", "Zeigt die Stelle des gewählten Songs und die Zahl der Songs in der Gruppe.", "Muestra el lugar de la canción seleccionada y el número de canciones del grupo.", "Affiche la place de la chanson sélectionnée et le nombre de chansons du groupe.", "Mostra la posizione del brano selezionato e il numero di brani del gruppo."],
    ["Volume of the song that plays in the song selection.", "Lautstärke des Songs, der in der Songauswahl läuft.", "Volumen de la canción que suena en la selección de canciones.", "Volume de la chanson qui passe dans le choix des chansons.", "Volume del brano che suona nella scelta dei brani."],
    ["How long the preview takes to reach its volume.", "Wie lange die Vorschau braucht, bis sie ihre Lautstärke erreicht.", "Cuánto tarda la vista previa en alcanzar su volumen.", "Le temps que met l’extrait à atteindre son volume.", "Quanto impiega l’anteprima a raggiungere il suo volume."],
    ["Show the video of the selected song behind the song selection.", "Zeigt das Video des gewählten Songs hinter der Songauswahl.", "Muestra el vídeo de la canción seleccionada detrás de la selección de canciones.", "Affiche la vidéo de la chanson sélectionnée derrière le choix des chansons.", "Mostra il video del brano selezionato dietro la scelta dei brani."],
    ["Use songs from more than one folder, for example from another disk.", "Songs aus mehreren Ordnern verwenden, zum Beispiel von einer anderen Festplatte.", "Usa canciones de más de una carpeta, por ejemplo de otro disco.", "Utilise les chansons de plusieurs dossiers, par exemple d’un autre disque.", "Usa brani da più di una cartella, per esempio da un altro disco."],
    ["If a folder has several charts of one song, list all of them. Otherwise one solo chart and one duet stand for the folder.", "Enthält ein Ordner mehrere Songdateien eines Songs, erscheinen alle in der Liste. Sonst stehen eine Solofassung und ein Duett für den Ordner.", "Si una carpeta tiene varios archivos de una misma canción, los muestra todos en la lista. Si no, una versión solista y un dueto representan la carpeta.", "Si un dossier contient plusieurs fichiers d’une même chanson, les affiche tous dans la liste. Sinon, une version solo et un duo représentent le dossier.", "Se una cartella ha più file dello stesso brano, li mostra tutti nell’elenco. Altrimenti una versione solista e un duetto rappresentano la cartella."],
    ["Which files in your song folders are not in the list, and why.", "Welche Dateien in deinen Songordnern nicht in der Liste sind und warum.", "Qué archivos de tus carpetas de canciones no están en la lista y por qué.", "Quels fichiers de tes dossiers de chansons ne sont pas dans la liste, et pourquoi.", "Quali file delle tue cartelle dei brani non sono nell’elenco e perché."],
    ["Use only songs whose file names the excerpt. Otherwise the game also finds excerpts by itself.", "Nur Songs verwenden, deren Datei den Ausschnitt nennt. Sonst findet das Spiel auch selbst Ausschnitte.", "Usa solo canciones cuyo archivo indica el fragmento. Si no, el juego también busca fragmentos por su cuenta.", "Utilise seulement les chansons dont le fichier indique le passage. Sinon, le jeu trouve aussi des passages lui-même.", "Usa solo i brani il cui file indica la parte da cantare. Altrimenti il gioco trova le parti anche da solo."],
    ["At the end of the song", "Am Ende des Songs", "Al final de la canción", "À la fin de la chanson", "Alla fine del brano"],
    ["Record and own best", "Rekord und eigenes Ergebnis", "Récord y tu mejor resultado", "Record et ton meilleur score", "Record e record personale"],
    ["Top 3 singers", "Top 3 Sänger", "Top 3 de jugadores", "Top 3 des joueurs", "Top 3 dei giocatori"],
    ["Random", "Zufall", "Aleatorio", "Aléatoire", "Casuale"],
    ["1 hit", "1 Treffer", "1 resultado", "1 résultat", "1 risultato"],
    ["{n} hits", "{n} Treffer", "{n} resultados", "{n} résultats", "{n} risultati"],
    ["F8 menu", "F8 Menü", "F8 menú", "F8 menu", "F8 menu"],
    ["F5 playlist", "F5 Playlist", "F5 playlist", "F5 playlist", "F5 playlist"],
    ["Song menu", "Songmenü", "Menú de la canción", "Menu de la chanson", "Menu del brano"],
    ["Choose who sings", "Sänger auswählen", "Elegir quién canta", "Choisir qui chante", "Scegli chi canta"],
    ["Medley with this song", "Medley mit diesem Song", "Medley con esta canción", "Medley avec cette chanson", "Medley con questo brano"],
    ["Medley from this group", "Medley aus dieser Gruppe", "Medley de este grupo", "Medley de ce groupe", "Medley da questo gruppo"],
    ["Medley of 5 random songs", "Medley aus 5 zufälligen Songs", "Medley de 5 canciones aleatorias", "Medley de 5 chansons au hasard", "Medley di 5 brani casuali"],
    ["Add to the queue", "Zur Medley-Liste hinzufügen", "Añadir a la cola", "Ajouter à la sélection", "Aggiungi alla coda"],
    ["Add the whole group", "Ganze Gruppe hinzufügen", "Añadir todo el grupo", "Ajouter tout le groupe", "Aggiungi tutto il gruppo"],
    ["Playlists", "Playlists", "Playlists", "Playlists", "Playlist"],
    ["Add to favorites", "Zu den Favoriten", "Añadir a favoritas", "Ajouter aux favoris", "Aggiungi ai preferiti"],
    ["Remove from favorites", "Aus den Favoriten entfernen", "Quitar de favoritas", "Retirer des favoris", "Togli dai preferiti"],
    ["Random song from all groups", "Zufälliger Song aus allen Gruppen", "Canción aleatoria de todos los grupos", "Chanson au hasard de tous les groupes", "Brano casuale da tutti i gruppi"],
    ["Playback without singing", "Playback ohne Singen", "Reproducir sin cantar", "Écouter sans chanter", "Ascolta senza cantare"],
    ["Check song file", "Songdatei prüfen", "Comprobar archivo", "Vérifier le fichier", "Controlla file"],
    ["Edit song", "Song bearbeiten", "Editar canción", "Modifier la chanson", "Modifica brano"],
    ["Select", "Auswählen", "Seleccionar", "Sélectionner", "Seleziona"],
    ["{n} songs", "{n} Songs", "Canciones: {n}", "Chansons : {n}", "Brani: {n}"],
    ["1 song", "1 Song", "1 canción", "1 chanson", "1 brano"],
    ["New playlist", "Neue Playlist", "Nueva playlist", "Nouvelle playlist", "Nuova playlist"],
    ["Rename playlist", "Playlist umbenennen", "Renombrar playlist", "Renommer la playlist", "Rinomina playlist"],
    ["Rename", "Umbenennen", "Renombrar", "Renommer", "Rinomina"],
    ["Type a name for the playlist", "Gib der Playlist einen Namen", "Escribe un nombre para la playlist", "Saisis un nom pour la playlist", "Scrivi un nome per la playlist"],
    ["The list needs a name.", "Die Playlist braucht einen Namen.", "La playlist necesita un nombre.", "La playlist a besoin d’un nom.", "Alla playlist serve un nome."],
    ["Another list has this name.", "Eine andere Playlist heißt schon so.", "Otra playlist ya tiene este nombre.", "Une autre playlist porte déjà ce nom.", "Un’altra playlist ha già questo nome."],
    ["Delete the playlist {name}?", "Playlist {name} löschen?", "¿Eliminar la playlist {name}?", "Supprimer la playlist {name} ?", "Eliminare la playlist {name}?"],
    ["Added to the playlist {name}", "In die Playlist {name} aufgenommen", "Añadida a la playlist {name}", "Ajoutée à la playlist {name}", "Aggiunto alla playlist {name}"],
    ["Taken out of the playlist {name}", "Aus der Playlist {name} genommen", "Quitada de la playlist {name}", "Retirée de la playlist {name}", "Tolto dalla playlist {name}"],
    ["The songs stay in your library.", "Die Songs bleiben in deiner Bibliothek.", "Las canciones se quedan en tu colección.", "Les chansons restent dans ta collection.", "I brani restano nella tua raccolta."],
    ["Keep it", "Behalten", "Conservar", "Garder", "Conserva"],
    ["Delete it", "Löschen", "Eliminar", "Supprimer", "Elimina"],
    ["Delete list", "Playlist löschen", "Eliminar playlist", "Supprimer la playlist", "Elimina playlist"],
    ["Add the song", "Song hinzufügen", "Añadir canción", "Ajouter la chanson", "Aggiungi brano"],
    ["Take the song out", "Song herausnehmen", "Quitar canción", "Retirer la chanson", "Togli brano"],
    ["Show songs", "Songs anzeigen", "Mostrar canciones", "Afficher les chansons", "Mostra brani"],
    ["Show in the song list", "In der Songliste zeigen", "Mostrar en la lista de canciones", "Afficher dans la liste des chansons", "Mostra nell’elenco dei brani"],
    ["Up", "Nach oben", "Subir", "Monter", "Su"],
    ["Down", "Nach unten", "Bajar", "Descendre", "Giù"],
    ["Import", "Importieren", "Importar", "Importer", "Importa"],
    ["Export", "Exportieren", "Exportar", "Exporter", "Esporta"],
    ["not in your library", "nicht in deiner Bibliothek", "no está en tu colección", "pas dans ta collection", "non è nella tua raccolta"],
    ["Songs: {n}, not in your library: {missing}", "Songs: {n}, nicht in deiner Bibliothek: {missing}", "Canciones: {n}, {missing} de ellas fuera de tu colección", "Chansons : {n}, dont {missing} hors de ta collection", "Brani: {n}, di cui {missing} non nella tua raccolta"],
    ["This playlist is empty.", "Diese Playlist ist leer.", "Esta playlist está vacía.", "Cette playlist est vide.", "Questa playlist è vuota."],
    ["None of these songs is in your library.", "Keiner dieser Songs ist in deiner Bibliothek.", "Ninguna de estas canciones está en tu colección.", "Aucune de ces chansons n’est dans ta collection.", "Nessuno di questi brani è nella tua raccolta."],
    ["Import a playlist", "Playlist importieren", "Importar una playlist", "Importer une playlist", "Importa una playlist"],
    ["Export the playlist", "Playlist exportieren", "Exportar la playlist", "Exporter la playlist", "Esporta la playlist"],
    ["Imported songs: {n}, not in your library: {missing}", "Importierte Songs: {n}, nicht in deiner Bibliothek: {missing}", "Canciones importadas: {n}, {missing} de ellas fuera de tu colección", "Chansons importées : {n}, dont {missing} hors de ta collection", "Brani importati: {n}, di cui {missing} non nella tua raccolta"],
    ["No songs were found in this file.", "In dieser Datei wurden keine Songs gefunden.", "No se encontraron canciones en este archivo.", "Aucune chanson trouvée dans ce fichier.", "Nessun brano trovato in questo file."],
    ["Exported to {path}", "Exportiert nach {path}", "Exportada a {path}", "Exportée vers {path}", "Esportata in {path}"],
    ["The playlist could not be written.", "Die Playlist konnte nicht geschrieben werden.", "No se pudo escribir la playlist.", "La playlist n’a pas pu être écrite.", "Impossibile scrivere la playlist."],
    ["The playlists could not be saved.", "Die Playlists konnten nicht gespeichert werden.", "No se pudieron guardar las playlists.", "Les playlists n’ont pas pu être enregistrées.", "Impossibile salvare le playlist."],
    ["The playlists could not be read. The file was kept as a backup.", "Die Playlists konnten nicht gelesen werden. Die Datei bleibt als Sicherung erhalten.", "No se pudieron leer las playlists. El archivo se guardó como copia.", "Les playlists n’ont pas pu être lues. Le fichier a été conservé comme copie.", "Impossibile leggere le playlist. Il file è stato conservato come copia."],
    ["Add a song folder", "Songordner hinzufügen", "Añadir una carpeta de canciones", "Ajouter un dossier de chansons", "Aggiungi una cartella di brani"],
    ["Main folder", "Hauptordner", "Carpeta principal", "Dossier principal", "Cartella principale"],
    ["Remove from the list", "Aus der Liste entfernen", "Quitar de la lista", "Retirer de la liste", "Togli dall’elenco"],
    ["This folder is in the list already.", "Dieser Ordner ist schon in der Liste.", "Esta carpeta ya está en la lista.", "Ce dossier est déjà dans la liste.", "Questa cartella è già nell’elenco."],
    ["Where shall we look?", "Wo sollen wir suchen?", "¿Dónde buscamos?", "Où allons-nous chercher ?", "Dove cerchiamo?"],
    ["One folder up", "Einen Ordner höher", "Subir una carpeta", "Dossier parent", "Cartella superiore"],
    ["Use this folder", "Diesen Ordner verwenden", "Usar esta carpeta", "Utiliser ce dossier", "Usa questa cartella"],
    ["Home folder", "Benutzerordner", "Carpeta personal", "Dossier personnel", "Cartella utente"],
    ["Downloads", "Downloads", "Descargas", "Téléchargements", "Download"],
    ["Music", "Musik", "Música", "Musique", "Musica"],
    ["Every song file is in the list.", "Alle Songdateien sind in der Liste.", "Todos los archivos de canciones están en la lista.", "Tous les fichiers de chansons sont dans la liste.", "Tutti i file dei brani sono nell’elenco."],
    ["Not valid: {problem}", "Ungültig: {problem}", "No válido: {problem}", "Non valide : {problem}", "Non valido: {problem}"],
    ["Audio file missing: {name}", "Audiodatei fehlt: {name}", "Falta el archivo de audio: {name}", "Fichier audio manquant : {name}", "File audio mancante: {name}"],
    ["File missing: {name}", "Datei fehlt: {name}", "Falta el archivo: {name}", "Fichier manquant : {name}", "File mancante: {name}"],
    ["The file cannot be read.", "Die Datei kann nicht gelesen werden.", "El archivo no se puede leer.", "Le fichier ne peut pas être lu.", "Impossibile leggere il file."],
    ["{name} stands for this folder", "{name} steht für diesen Ordner", "{name} representa esta carpeta", "{name} représente ce dossier", "{name} rappresenta questa cartella"],
    ["The folder does not exist.", "Der Ordner existiert nicht.", "La carpeta no existe.", "Le dossier n’existe pas.", "La cartella non esiste."],
    ["Build your own queue · up to 90 songs", "Stelle deine Liste zusammen · bis zu 90 Songs", "Crea tu lista · hasta 90 canciones", "Crée ta sélection · jusqu’à 90 chansons", "Crea la tua lista · fino a 90 brani"],
    ["Your queue · {n}/90", "Deine Liste · {n}/90", "Tu lista · {n}/90", "Ta sélection · {n}/90", "La tua lista · {n}/90"],
    ["The camera needs the Media Feature Pack, which this Windows does not have.", "Die Kamera braucht das Media Feature Pack, das diesem Windows fehlt.", "La cámara necesita el Media Feature Pack, que falta en este Windows.", "La caméra a besoin du Media Feature Pack, qui manque à ce Windows.", "La fotocamera richiede il Media Feature Pack, che manca in questo Windows."],
    ["Up/Down = choose   Enter = open   Del = reset   Esc = back", "Hoch/Runter = wählen   Enter = öffnen   Entf = zurücksetzen   Esc = zurück", "↑/↓ = elegir   Intro = abrir   Supr = restablecer   Esc = volver", "↑/↓ = choisir   Entrée = ouvrir   Suppr = réinitialiser   Échap = retour", "↑/↓ = scegli   Invio = apri   Canc = ripristina   Esc = indietro"],
    ["Up/Down = choose   Left/Right = change   Enter = open   Del = reset   Esc = back", "Hoch/Runter = wählen   Links/Rechts = ändern   Enter = öffnen   Entf = zurücksetzen   Esc = zurück", "↑/↓ = elegir   ←/→ = cambiar   Intro = abrir   Supr = restablecer   Esc = volver", "↑/↓ = choisir   ←/→ = modifier   Entrée = ouvrir   Suppr = réinitialiser   Échap = retour", "↑/↓ = scegli   ←/→ = cambia   Invio = apri   Canc = ripristina   Esc = indietro"],
    ["Up/Down = choose   Enter = select   Esc = back", "Hoch/Runter = wählen   Enter = übernehmen   Esc = zurück", "↑/↓ = elegir   Intro = aceptar   Esc = volver", "↑/↓ = choisir   Entrée = valider   Échap = retour", "↑/↓ = scegli   Invio = conferma   Esc = indietro"],
    ["That is possible after the song.", "Das geht nach dem Song.", "Eso es posible después de la canción.", "C’est possible après la chanson.", "È possibile dopo la canzone."],
    ["This counts from the next song on.", "Das gilt ab dem nächsten Song.", "Esto se aplica a partir de la próxima canción.", "Cela s’applique à partir de la prochaine chanson.", "Vale a partire dalla prossima canzone."],
    ["Settings, without losing the song", "Einstellungen, ohne den Song zu verlieren", "Ajustes, sin perder la canción", "Paramètres, sans perdre la chanson", "Impostazioni, senza perdere la canzone"],
    ["For televisions that show the picture later than they play the sound. The test is under Assign and test microphones.", "Für Fernseher, die das Bild später zeigen, als sie den Ton spielen. Der Test steht unter „Mikrofone zuordnen und testen“.", "Para teles en las que la imagen llega después del sonido. La prueba está en Asignar y probar micrófonos.", "Pour les télés où l’image arrive après le son. Le test se trouve sous Attribuer et tester les micros.", "Per le TV in cui l’immagine arriva dopo il suono. La prova è in Assegna e prova i microfoni."],
    ["Save a picture of the screen", "Ein Bild vom Bildschirm speichern", "Guardar una imagen de la pantalla", "Enregistrer une image de l’écran", "Salva un’immagine dello schermo"],
    ["Put the song into the list or take it out", "Den Song in die Liste aufnehmen oder herausnehmen", "Añadir la canción a la lista o quitarla", "Ajouter la chanson à la liste ou la retirer", "Metti il brano nella lista o toglilo"],
    ["Put the song into the playlist or take it out", "Den Song in die Playlist aufnehmen oder herausnehmen", "Añadir la canción a la playlist o quitarla", "Ajouter la chanson à la playlist ou la retirer", "Aggiungere il brano alla playlist o toglierlo"],
    ["Choose the playlist for the song", "Die Playlist für den Song wählen", "Elegir la playlist para la canción", "Choisir la playlist pour la chanson", "Scegliere la playlist per il brano"],
    ["Show the songs of the list", "Die Songs der Liste zeigen", "Mostrar las canciones de la lista", "Afficher les chansons de la liste", "Mostra i brani della lista"],
    ["Sing the list as a medley", "Die Liste als Medley singen", "Cantar la lista como medley", "Chanter la liste en medley", "Canta la lista come medley"],
    ["Move the song up or down", "Den Song nach oben oder unten verschieben", "Mover la canción hacia arriba o hacia abajo", "Déplacer la chanson vers le haut ou le bas", "Sposta il brano in su o in giù"],
    ["Delete the list, or take the song out", "Die Liste löschen oder den Song herausnehmen", "Borrar la lista o quitar la canción", "Supprimer la liste ou retirer la chanson", "Elimina la lista o togli il brano"],
    ["Remove the voice or bring it back", "Den Gesang entfernen oder zurückholen", "Quitar la voz o recuperarla", "Enlever la voix ou la remettre", "Togli la voce o falla tornare"],
    ["Camera on or off", "Kamera ein oder aus", "Cámara sí o no", "Activer ou couper la caméra", "Accendi o spegni la fotocamera"],
    ["Use a joker of this team", "Einen Joker dieses Teams nutzen", "Usar un comodín de este equipo", "Utiliser un joker de cette équipe", "Usa un jolly di questa squadra"],
    ["Turn the pages of the queue", "In der Medley-Liste blättern", "Pasar las páginas de la lista del medley", "Parcourir les pages de la sélection", "Sfoglia le pagine della lista del medley"],
    ["Take the last song out of the queue", "Den letzten Song aus der Medley-Liste nehmen", "Quitar la última canción de la lista del medley", "Retirer la dernière chanson de la sélection", "Togli l’ultimo brano dalla lista del medley"],
];

/// Keys and translations of one language.
type Catalog = &'static [(&'static str, &'static str)];

const ADDITIONAL: &[(Language, Catalog)] = &[
    (Language::ChineseSimplified, &include!("locales/zh-Hans.rs")),
    (Language::Hindi, &include!("locales/hi.rs")),
    (Language::Bengali, &include!("locales/bn.rs")),
    (Language::PortugueseBrazil, &include!("locales/pt-BR.rs")),
    (Language::Indonesian, &include!("locales/id.rs")),
    (Language::Russian, &include!("locales/ru.rs")),
    (Language::Japanese, &include!("locales/ja.rs")),
    (Language::NigerianPidgin, &include!("locales/pcm.rs")),
    (Language::Marathi, &include!("locales/mr.rs")),
    (Language::Vietnamese, &include!("locales/vi.rs")),
    (Language::Telugu, &include!("locales/te.rs")),
    (Language::Swahili, &include!("locales/sw.rs")),
    (Language::Hausa, &include!("locales/ha.rs")),
    (Language::Turkish, &include!("locales/tr.rs")),
    (Language::Tagalog, &include!("locales/tl.rs")),
    (Language::Tamil, &include!("locales/ta.rs")),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
    fn placeholders(s: &str) -> HashMap<&str, usize> {
        let mut counts = HashMap::new();
        let mut chars = s.char_indices();
        while let Some((index, ch)) = chars.next() {
            assert_ne!(ch, '}', "unmatched closing brace in {s:?}");
            if ch != '{' {
                continue;
            }
            let start = index + 1;
            let end = loop {
                let (index, ch) = chars
                    .next()
                    .unwrap_or_else(|| panic!("unclosed placeholder in {s:?}"));
                assert_ne!(ch, '{', "nested placeholder in {s:?}");
                if ch == '}' {
                    break index;
                }
            };
            let name = &s[start..end];
            assert!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'),
                "invalid placeholder in {s:?}"
            );
            *counts.entry(name).or_default() += 1;
        }
        counts
    }
    #[test]
    fn catalogs_have_unique_keys_complete_text_and_matching_arguments() {
        // The columns of `MESSAGES`, then every other language exactly once.
        assert_eq!(
            Language::ALL[..5],
            [
                Language::English,
                Language::German,
                Language::Spanish,
                Language::French,
                Language::Italian
            ]
        );
        let additional: Vec<_> = ADDITIONAL.iter().map(|(language, _)| *language).collect();
        assert_eq!(additional, Language::ALL[5..]);
        for (_, catalog) in ADDITIONAL {
            assert_eq!(catalog.len(), MESSAGES.len());
            let keys: HashSet<_> = catalog.iter().map(|(key, _)| *key).collect();
            assert_eq!(keys.len(), MESSAGES.len());
            assert!(MESSAGES.iter().all(|row| keys.contains(row[0])));
        }
        let mut keys = HashSet::new();
        for row in MESSAGES {
            assert!(keys.insert(row[0]), "duplicate message: {}", row[0]);
            for language in Language::ALL {
                let translated = translate(language, row[0]);
                assert!(!translated.trim().is_empty());
                assert_eq!(placeholders(row[0]), placeholders(translated), "{}", row[0]);
            }
        }
        for language in Language::ALL {
            assert_eq!(
                translate(language, "unregistered message"),
                "unregistered message"
            );
        }
    }
    /// Settings row labels and the Background values are shown together on
    /// one screen; a shared translation (e.g. Motion = Animation) makes two
    /// different settings indistinguishable.
    #[test]
    fn settings_labels_and_background_values_are_distinct_in_every_language() {
        const SETTINGS_TEXT: &[&str] = &[
            "Microphones",
            "Theme",
            "Background",
            "Collage count",
            "Collage volume",
            "Collage song length",
            "Language",
            "Meet Canti",
            "Canti",
            "Motion",
            "Lyrics size",
            "Sound effects",
            "Video collage",
            "Animation",
        ];
        for language in Language::ALL {
            let mut seen = HashMap::new();
            for source in SETTINGS_TEXT {
                let translated = translate(language, source);
                if let Some(previous) = seen.insert(translated, *source) {
                    panic!("{language:?}: {previous:?} and {source:?} both read {translated:?}");
                }
            }
        }
    }
    /// A muted microphone needs another remedy than a broken one, so nobody may
    /// confuse the two notices.
    #[test]
    fn a_muted_and_a_failed_microphone_read_differently_in_every_language() {
        use crate::mic_test::{mic_notice, MUTED_HELP};
        use rsing_platform::mic::MicState;
        assert_eq!(mic_notice(MicState::Works), None);
        let [muted, failed] = [MicState::Muted, MicState::Failed].map(|m| mic_notice(m).unwrap());
        for language in Language::ALL {
            assert_ne!(translate(language, muted), translate(language, failed));
            if language != Language::default() {
                for source in [muted, MUTED_HELP] {
                    assert_ne!(translate(language, source), source, "{language:?}");
                }
            }
        }
    }
    #[test]
    fn all_catalogs_shape_with_embedded_fonts_only() {
        let mut text = rsing_render::TextRenderer::embedded_only();
        for language in Language::ALL {
            set_language(language);
            for value in MESSAGES
                .iter()
                .map(|r| tr(r[0]))
                .chain([language.native_name()])
            {
                for font in [
                    rsing_render::FontSpec::body(24.),
                    rsing_render::FontSpec::heading(36.),
                ] {
                    assert!(
                        text.has_glyphs(value, font),
                        "missing glyph in {language:?}: {value}"
                    );
                }
            }
        }
        set_language(Language::default());
    }

    #[test]
    #[ignore = "100 complete language cycles with GPU readback; synthetic scenes only"]
    fn localization_gpu_language_cycle_soak() {
        use rsing_render::{Color, DrawList, FontSpec, Renderer, Target};
        use std::hash::{Hash, Hasher};
        let started = std::time::Instant::now();
        let gpu = rsing_render::create_gpu().expect("GPU required for localization soak");
        let mut text = rsing_render::TextRenderer::embedded_only();
        eprintln!("embedded font startup: {:?}", started.elapsed());
        let (texture, view) = rsing_render::offscreen_target(&gpu.device, 1280, 720);
        let target = Target {
            view: &view,
            width: 1280,
            height: 720,
        };
        let mut renderer = Renderer::new(gpu);
        let mut hashes = [0; Language::ALL.len()];
        let mut stable_cache = None;
        for cycle in 0..100 {
            for lang in Language::ALL {
                set_language(lang);
                let gpu = renderer.gpu();
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                let mut list = DrawList::new();
                for (row, value) in [
                    lang.native_name(),
                    tr("Settings"),
                    tr("Canti brings the fire. You bring the voice."),
                    tr("No songs found"),
                    tr("Choose player profile"),
                    "Canti · Alex · 0 1 2 5 11 21",
                ]
                .iter()
                .enumerate()
                {
                    text.draw(
                        &gpu.device,
                        &gpu.queue,
                        &mut list,
                        32.,
                        24. + row as f32 * 100.,
                        value,
                        if row < 2 {
                            FontSpec::heading(36.)
                        } else {
                            FontSpec::body(28.)
                        },
                        Color::WHITE,
                        Some(1200.),
                    );
                }
                renderer.render(&mut text.atlas, &target, Some(Color::BLACK), &list);
                let pixels = rsing_render::readback_rgba8(renderer.gpu(), &texture, 1280, 720);
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                pixels.hash(&mut hash);
                if cycle == 0 {
                    hashes[lang as usize] = hash.finish();
                } else {
                    assert_eq!(
                        hashes[lang as usize],
                        hash.finish(),
                        "glyph corruption at cycle {cycle}, {lang:?}"
                    );
                }
            }
            let counts = text.cache_counts();
            if let Some(expected) = stable_cache {
                assert_eq!(counts, expected, "cache growth at cycle {cycle}");
            } else {
                stable_cache = Some(counts);
            }
            if cycle % 10 == 9 {
                eprintln!(
                    "cycle {}: caches {:?}, elapsed {:?}",
                    cycle + 1,
                    counts,
                    started.elapsed()
                );
            }
        }
        set_language(Language::default());
    }

    #[test]
    fn a_space_stands_only_behind_a_narrow_full_stop() {
        assert_eq!(sentences("Saved.", "More."), "Saved. More.");
        assert_eq!(sentences("保存しました。", "次。"), "保存しました。次。");
    }
    #[test]
    fn placeholder_audit_counts_repetitions_and_formatting_preserves_values() {
        assert_ne!(placeholders("{item} then {item}"), placeholders("{item}"));

        set_language(Language::Spanish);
        assert_eq!(
            message(
                "{device} · channel {channel}",
                &[
                    ("device", "{channel} / Alex".into()),
                    ("channel", "3".into())
                ],
            ),
            "{channel} / Alex · canal 3"
        );
        assert_eq!(
            message("{item} + {item}", &[("item", "{literal}".into())]),
            "{literal} + {literal}"
        );
        set_language(Language::default());
    }
    #[test]
    fn live_switch_preserves_actions_names_and_argument_contents() {
        let menu = crate::main_menu();
        for language in Language::ALL {
            set_language(language);
            assert_eq!(tr("Settings"), translate(language, "Settings"));
            assert_eq!(menu.items[0].0, "Sing");
            let players = crate::PlayerSelectState::new(&["Settings".into(), "".into()]);
            assert_eq!(players.result()[0], "Settings");
            assert_eq!(players.result()[1], numbered("Player {n}", 2));
            for source in MESSAGES.iter().map(|row| row[0]).chain([
                "{device} then {channel} then {device}",
                "{channel} then {device} then {channel}",
            ]) {
                let counts = placeholders(tr(source));
                let args: Vec<_> = counts
                    .keys()
                    .map(|name| (*name, format!("⟦{name}: {{channel}} / 音⟧")))
                    .collect();
                let msg = message(source, &args);
                for (name, value) in &args {
                    assert_eq!(
                        msg.matches(value.as_str()).count(),
                        counts[name],
                        "argument {name} in {source} ({language:?})"
                    );
                }
            }
        }
        set_language(Language::default());
    }
}
