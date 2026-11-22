# Administration et double authentification

[English](../administration.md)

L’administration web est accessible avec un compte actif auquel le rôle
d’administrateur a été attribué. Le compte doit avoir configuré la double
authentification TOTP et l’avoir utilisée pour ouvrir la session.

## Mon profil

Ouvrez **Mon profil** depuis le menu ou le bouton de votre compte. La page
`/profile` affiche votre identifiant, votre rôle et votre quota. Dans **Sécurité
et accès**, vous pouvez configurer la double authentification, gérer les
appareils connectés et changer de mot de passe.

## Désigner un administrateur

Le rôle s’attribue en ligne de commande, service à l’arrêt. Utilisez un compte
existant, ici `alice`.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users admin alice
sudo systemctl start litecloud
```

La commande déconnecte les sessions du compte. Reconnectez-vous et activez la
double authentification dans votre profil. Le menu **Administration** apparaît
après validation du second facteur. Il ouvre la page `/admin`. Vous pouvez y
consulter les comptes, modifier les quotas et
[les seuils d’aperçu](previews.md), ainsi que gérer
[les invitations et les liens de récupération](account-links.md).

Pour retirer le rôle, arrêtez le service et lancez
`sudo litecloud-admin users admin alice --remove`. Retirer le rôle conserve le
second facteur. À l’arrêt, `sudo litecloud-admin users list` indique aussi le
rôle et l’état du TOTP.

## Configurer la double authentification

1. Dans **Mon profil → Sécurité et accès**, saisissez votre mot de passe actuel
   et choisissez **Configurer le 2FA**.
2. Scannez le QR code avec votre application TOTP ou saisissez la clé à la main.
   Configurez des codes à six chiffres qui changent toutes les 30 secondes. Le
   navigateur génère le QR code localement.
3. Saisissez le premier code pour activer la protection. La configuration expire
   après dix minutes. Après cinq erreurs, recommencez avec votre mot de passe.
4. Enregistrez les dix codes de secours dans un gestionnaire de mots de passe ou
   sur papier. Ils s’affichent une seule fois et chacun ne peut servir qu’une
   fois. À la connexion, ils remplacent le code de l’application. Le mot de
   passe reste nécessaire.

L’activation remplace le cookie de session et révoque les autres sessions, les
mots de passe d’application et les liens publics. Il faut autoriser à nouveau
les appareils Nextcloud concernés. L’autorisation passe par une session web
validée par le second facteur.

À la connexion, saisissez votre mot de passe, puis un code de l’application ou
un code de secours. La demande expire au bout de cinq minutes. Si un code TOTP
vient d’être accepté, attendez le suivant. Après cinq codes incorrects,
LiteCloud bloque les vérifications du compte pendant cinq minutes, même si vous
recommencez depuis une autre session ou redémarrez le serveur. Gardez les
horloges du téléphone et du serveur à l’heure. Le serveur accepte un décalage
d’une période de chaque côté.

Pour désactiver le TOTP, saisissez votre mot de passe et un nouveau code de
l’application ou un code de secours. LiteCloud déconnecte les sessions et
révoque les mots de passe d’application et les liens publics. Un administrateur
retrouve l’accès web à l’administration lorsqu’il configure à nouveau son second
facteur et se reconnecte.

## Perte du téléphone et des codes de secours

Si vous avez perdu le téléphone et les codes de secours, un opérateur qui a
accès au serveur peut réinitialiser le second facteur à l’arrêt.

```sh
sudo systemctl stop litecloud
sudo litecloud-admin users reset-totp alice
sudo systemctl start litecloud
```

La commande efface le second facteur et les codes de secours et révoque les
accès du compte. Le mot de passe et les fichiers sont conservés. Connectez-vous
avec le mot de passe et configurez une nouvelle application d’authentification.
Changer seulement le mot de passe conserve le second facteur.

## Confirmer une modification de l’administration

Pour enregistrer un quota ou un seuil d’aperçu, modifier la langue par défaut ou
créer ou révoquer un lien de compte, saisissez un nouveau code TOTP dans la
fenêtre de confirmation. Vous pouvez consulter les réglages avec votre session
d’administration. Si le code est refusé, le formulaire conserve vos
modifications et efface le champ du code. Un code accepté ne sert qu’une fois, y
compris à la connexion. Les codes de secours servent à la connexion et à la
récupération du compte.

Pour chaque modification, l’API vérifie la session, son rôle, le second facteur,
l’origine et l’en-tête `X-LiteCloud-Admin-Code`. Gardez le code hors des
journaux. La vérification et l’écriture partagent une transaction SQLite. Un
échec d’écriture laisse le code disponible et deux requêtes concurrentes ne
peuvent pas employer le même code. Les nouvelles opérations administratives
doivent passer par `mfa::confirmed_admin_action`. Les échecs partagent la limite
de cinq essais de la connexion.
[RFC 6238](https://www.rfc-editor.org/rfc/rfc6238#section-5.2).

## Modifier les quotas

Dans **Administration**, cliquez sur le crayon du compte voulu pour voir son
espace utilisé et modifier son quota en Gio. Les valeurs fractionnaires sont
arrondies à l’octet le plus proche. L’interface limite la saisie à ce que
JavaScript peut représenter exactement.

Baisser le quota conserve les fichiers existants. Les nouveaux envois utilisent
le quota modifié. Un transfert déjà accepté peut se terminer avec le quota
précédent.

La barre distingue les fichiers, la corbeille et les transferts temporaires. Le
signe `≈` précède la dernière mesure complète pendant le recalcul.
**Actualiser** relit la mesure enregistrée dans SQLite.
[Calcul de l’espace utilisé](storage-usage.md).

## Modifier la langue de l’instance

Dans **Administration**, modifiez **Langue par défaut de l’instance**,
choisissez l’anglais ou le français, puis confirmez avec un nouveau code TOTP.
Une nouvelle instance utilise l’anglais. Les comptes réglés sur **Défaut
instance** suivent ce réglage. Le choix enregistré par un compte est prioritaire
et s’applique sur les autres navigateurs après connexion.

Avant la connexion, le réglage de l’instance s’applique sauf si une langue a été
choisie sur ce navigateur. Rechargez les autres pages ouvertes pour qu’elles
prennent en compte le nouveau réglage.

## Secrets et sauvegardes

SQLite conserve les secrets TOTP chiffrés avec XChaCha20-Poly1305 et les
empreintes des codes de secours, associées au compte. La clé de 32 octets
`LITECLOUD_DATA_DIR/.mfa-key` chiffre aussi les secrets des liens publics avec
un contexte distinct. Gardez SQLite et cette clé ensemble dans les sauvegardes
privées, même si personne n’utilise le TOTP. Sous Linux, laissez la clé en mode
0600 et sous la propriété du compte système LiteCloud.

Si la clé a été perdue, restaurez celle qui correspond à la base. Une autre clé
ne permet pas de déchiffrer les secrets. Gardez en privé la clé, les QR codes et
les codes de secours. Une [sauvegarde complète](backups.md) inclut la clé. À la
restauration, LiteCloud vérifie les secrets chiffrés, conserve les rôles et
seconds facteurs et révoque les anciens accès. Les exports d’identités omettent
les rôles et les données de double authentification.

## Mettre à jour une instance existante

Avant la mise à jour, conservez une sauvegarde complète et vérifiée. LiteCloud
applique les migrations SQLite à l’ouverture de la base. Pour revenir à un
ancien binaire, il faut la base et la clé sauvegardées avant la mise à jour,
ainsi que des fichiers cohérents avec cette base.

| Version de LiteCloud | Schéma | Changement                                  |
| -------------------- | ------ | ------------------------------------------- |
| 0.6.0                | 3      | TOTP et rôle administrateur                 |
| 0.7.0                | 4      | Tailles des dossiers conservées dans SQLite |
| 0.8.0                | 5 et 6 | Seuils d’aperçu et occupation du stockage   |
| 0.9.0                | 7      | Liens d’invitation et de récupération       |
| 0.10.0               | 8      | Liens publics de fichiers                   |
| 0.12.0               | 9      | Langue de l’instance et langue des comptes  |

Lors du passage au schéma 3, les comptes existants gardent leurs sessions et
chacun peut ensuite configurer le TOTP. Le rôle administrateur s’attribue
séparément. Le passage au schéma 9 fait hériter les comptes existants de la
langue de l’instance.

Si vous avez déjà sauvegardé les fichiers à part, vous pouvez aussi copier les
métadonnées et la configuration dans un dossier privé sous `/root`. Adaptez le
chemin des données si vous utilisez un autre dossier.

```sh
sudo systemctl stop litecloud
sudo python3 - <<'PY'
import os
import pathlib
import shutil
import sqlite3
import tempfile

os.umask(0o077)
source = pathlib.Path('/var/lib/litecloud/data')
database = source / 'litecloud.sqlite3'
if not database.is_file():
    raise SystemExit('La base est introuvable. Vérifiez le dossier de données.')
target = pathlib.Path(tempfile.mkdtemp(prefix='litecloud-pre-update-', dir='/root'))
with sqlite3.connect(database.as_uri() + '?mode=ro', uri=True) as original:
    with sqlite3.connect(target / 'litecloud.sqlite3') as saved:
        original.backup(saved)
        if saved.execute('PRAGMA quick_check').fetchone()[0] != 'ok':
            raise SystemExit('La copie de la base échoue au contrôle d’intégrité.')
key = source / '.mfa-key'
if key.exists():
    shutil.copyfile(key, target / '.mfa-key')
shutil.copyfile('/etc/litecloud/litecloud.env', target / 'litecloud.env')
print('Métadonnées sauvegardées dans', target)
PY
```

Après vérification, redémarrez le service si vous voulez que le paquet le
redémarre pendant la mise à jour. Suivez ensuite la
[procédure de mise à jour](deployment.md#mise-à-jour-et-désinstallation).
