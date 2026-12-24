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
pub fn numbered(source: &str, n: usize) -> String {
    message(source, &[("n", n.to_string())])
}
const MESSAGES: &[[&str; 5]] = &[
    ["Damaged settings were reset. A backup was kept.", "Beschädigte Einstellungen wurden zurückgesetzt. Eine Sicherung bleibt erhalten.", "Se restablecieron los ajustes dañados. Se guardó una copia.", "Les réglages endommagés ont été réinitialisés. Une copie a été conservée.", "Impostazioni danneggiate ripristinate. È stata conservata una copia."],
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
    ["Build your own queue · up to 10 songs", "Stelle deine Liste zusammen · bis zu 10 Songs", "Crea tu lista · hasta 10 canciones", "Crée ta sélection · jusqu’à 10 chansons", "Crea la tua lista · fino a 10 brani"],
    ["Random medleys", "Zufällige Medleys", "Medleys aleatorios", "Medleys aléatoires", "Medley casuali"],
    ["Let the music surprise you", "Lass dich überraschen", "Déjate sorprender", "Laisse-toi surprendre", "Lasciati sorprendere"],
    ["Your queue · {n}/10", "Deine Liste · {n}/10", "Tu lista · {n}/10", "Ta sélection · {n}/10", "La tua lista · {n}/10"],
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
    ["Medley round · {n} songs · average score", "Medley-Runde · {n} Songs · Durchschnitt", "Ronda medley · {n} canciones · promedio", "Manche medley · {n} chansons · moyenne", "Turno medley · {n} brani · media"],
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
    ["Songs", "Lieder", "Canciones", "Chansons", "Brani"],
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
    ["Song", "Lied", "Canción", "Chanson", "Brano"],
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
        "1-4 = player   Up/Down = device   Left/Right = channel   Esc = back",
        "1–4 = Spieler   ↑/↓ = Gerät   ←/→ = Kanal   Esc = zurück",
        "1–4 = jugador   ↑/↓ = dispositivo   ←/→ = canal   Esc = volver",
        "1–4 = joueur   ↑/↓ = appareil   ←/→ = canal   Échap = retour",
        "1–4 = giocatore   ↑/↓ = dispositivo   ←/→ = canale   Esc = indietro",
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
    ["Picture offset", "Bildversatz", "Desfase de imagen", "Décalage de l'image", "Sfasamento immagine"],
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
