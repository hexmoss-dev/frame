# French translation for Frame.

translator-credits = sachesi
about-summary = Visionner des images

app-title = Visionneur d’images
window-title = { $name } — Visionneur d’images
picture-accessible-name = Image
picture-position = { $current } sur { $total }

dialog-open-picture = Ouvrir une image
dialog-save-copy = Enregistrer une copie
filter-pictures = Images
filter-png = Image PNG
filter-jpeg = Image JPEG

menu-open = Ouvrir…
menu-open-with = Ouvrir avec
menu-file = Fichier
menu-edit = Édition
menu-view = Affichage
menu-go = Aller
menu-tools = Outils
menu-details = Détails
menu-quick-edit = Édition rapide
menu-color = Couleur
menu-size = Taille

action-previous-picture = Image précédente
action-next-picture = Image suivante
action-fullscreen = Plein écran
action-leave-fullscreen = Quitter le plein écran
action-edit = Modifier
action-cancel = Annuler
action-done = Terminé
action-copy = Copier
action-save = Enregistrer
action-save-copy = Enregistrer une copie
action-rotate-left = Pivoter à gauche
action-rotate-right = Pivoter à droite
action-flip-horizontally = Retourner horizontalement
action-flip-vertically = Retourner verticalement
action-set-wallpaper = Définir comme fond d’écran
action-move-to-trash = Mettre à la corbeille
action-undo = Annuler
action-redo = Rétablir

edit-tool-crop = Recadrer
edit-tool-pen = Stylo
edit-tool-highlighter = Surligneur
edit-tool-arrow = Flèche
edit-tool-box = Cadre
edit-tool-text = Texte
edit-tool-redact = Masquer
edit-tool-step = Étape numérotée
edit-color-red = Rouge
edit-color-yellow = Jaune
edit-color-green = Vert
edit-color-blue = Bleu
edit-color-black = Noir
edit-size-small = Fin
edit-size-medium = Moyen
edit-size-large = Épais
edit-text-placeholder = Texte
edit-tooltip-key = { $label } ({ $key })
edit-tooltip-undo = Annuler (Ctrl+Z)
edit-tooltip-redo = Rétablir (Ctrl+Maj+Z)
edit-tooltip-copy = Copier (Ctrl+C)
edit-unsaved-title = Modifications non enregistrées
edit-unsaved-body = Vous avez des modifications non enregistrées pour « { $name } ».
edit-keep-editing = Continuer l’édition
edit-discard = Ignorer

shortcut-open = Ouvrir
shortcut-first-picture = Première image
shortcut-last-picture = Dernière image
shortcut-zoom-in = Zoom avant
shortcut-zoom-out = Zoom arrière
shortcut-whole-picture = Image entière
shortcut-actual-size = Taille réelle

empty-no-picture-title = Aucune image ouverte
empty-no-picture-description = Ouvrez une image pour la voir ainsi que les autres images de son dossier.
empty-unreadable-title = Impossible d’ouvrir l’image
empty-unreadable-description = Ce fichier est peut-être endommagé ou dans un format non pris en charge.
empty-unreadable-not-found = Ce fichier est introuvable.
empty-unreadable-permission = Vous n’avez pas la permission d’ouvrir ce fichier.

toast-no-pictures-in-folder = Aucune image dans « { $name } »
toast-unsupported-file = « { $name } » n’est pas une image prise en charge
toast-cannot-choose-picture = Impossible de choisir une image : { $error }
toast-picture-copied = Image copiée
toast-moved-to-trash = « { $name } » déplacée dans la corbeille
toast-cannot-trash = Impossible de déplacer « { $name } » dans la corbeille
toast-wallpaper-set = Définie comme fond d’écran
toast-cannot-set-wallpaper = Impossible de définir « { $name } » comme fond d’écran
toast-cannot-rotate = Impossible de faire pivoter « { $name } »
toast-cannot-flip = Impossible de retourner « { $name } »
toast-cannot-restore = Impossible de restaurer l’image
toast-saved = « { $name } » enregistrée
toast-saved-copy = Copie « { $name } » enregistrée
toast-cannot-save = Impossible d’enregistrer « { $name } » : { $error }
toast-cannot-copy-edited = Impossible de copier l’image : { $error }
toast-cannot-load-edit = Impossible de préparer « { $name } » pour l’édition

detail-dimensions = Dimensions
detail-dimensions-value =
    { $height ->
        [one] { $width } × { $height } pixel
       *[other] { $width } × { $height } pixels
    }
detail-size = Taille
detail-modified = Modifié
detail-taken = Prise de vue
detail-camera = Appareil photo
detail-lens = Objectif
detail-exposure = Exposition
detail-folder = Dossier

exposure-seconds = { $value }{"\u00A0"}s
exposure-fraction-seconds = 1/{ $value }{"\u00A0"}s
exposure-iso = ISO{"\u00A0"}{ $value }
exposure-focal-length = { $value }{"\u00A0"}mm

size-bytes =
    { $count ->
        [one] { $count } octet
       *[other] { $count } octets
    }
size-kb = { $value } ko
size-mb = { $value } Mo
size-gb = { $value } Go
