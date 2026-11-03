# Architecture de départ

## Objectif

Servir les fichiers d'une famille, avec une cible minimale de dix comptes, sur
un serveur ancien disposant de 1 Go de RAM. La simplicité d'exploitation et une
consommation mémoire maîtrisée priment sur les fonctionnalités collaboratives.

Le nombre de comptes n'est pas une limite codée. La charge réelle dépendra des
transferts simultanés, du nombre de fichiers et des opérations de
synchronisation.

## Décisions initiales

| Sujet         | Décision                                                | Conséquence                                             |
| ------------- | ------------------------------------------------------- | ------------------------------------------------------- |
| Serveur HTTP  | Rust, Axum et Tokio                                     | Écosystème HTTP éprouvé, contrôle des allocations       |
| Exécution     | Une boucle asynchrone, pool bloquant limité à 4 threads | Peu de threads au repos ; ne pas bloquer la boucle HTTP |
| Métadonnées   | SQLite, à ajouter avec le stockage                      | Pas de processus de base de données séparé              |
| Contenu       | Fichiers sur disque, à implémenter                      | Pas de BLOB géant en mémoire ou en base                 |
| Frontend      | Preact, TypeScript, Vite, CSS natif                     | Assets statiques, aucune exécution Node en production   |
| API           | API native et adaptation WebDAV/OCS séparées            | La compatibilité ne dicte pas tout le modèle interne    |
| Configuration | Variables d'environnement explicites                    | Démarrage simple, valeurs invalides refusées            |

Preact est un choix initial réversible. Il évite d'introduire une grosse
bibliothèque de composants avant de connaître les besoins. React apporterait un
écosystème plus large ; Svelte serait aussi possible mais introduirait une autre
syntaxe de composants. Ce choix agit surtout sur le navigateur, pas sur la RAM
du serveur.

SQLite n'est pas encore une dépendance. Son intégration devra choisir un accès
borné aux connexions et exécuter les requêtes bloquantes hors de la boucle HTTP.
Il n'y a pas de cache Redis ni de service de recherche ou de prévisualisation.

## Frontières à conserver lors de l'ajout du stockage

```text
Interface web ─────── API native ───────┐
                                      ├── Opérations de fichiers
Client Nextcloud ─── WebDAV / OCS ──────┘      ├── Disque : contenu
                                             └── SQLite : métadonnées
```

Les deux API devront appeler les mêmes opérations métier : autorisation, quota,
lecture, écriture, déplacement. Le décodage XML WebDAV et les réponses OCS
restent aux frontières HTTP. Le code actuel n'introduit pas de couches vides
pour anticiper ces modules.

## Garde-fous mémoire à implémenter

- Transférer les fichiers en streaming avec des tampons de taille bornée.
- Limiter explicitement les transferts et les calculs coûteux simultanés ; un
  pool de quatre threads ne borne pas la mémoire des requêtes en attente.
- Borner les listes de fichiers et les réponses `PROPFIND`, notamment `Depth`.
- Éviter les caches globaux non bornés et les tâches de fond systématiques.
- Borner la concurrence du hachage des mots de passe : sa mémoire par opération
  doit être comptée dans le budget.
- Rester sur une architecture CPU générique ; ne pas compiler avec
  `target-cpu=native` pour un binaire destiné à une autre machine de 2010.

Cibles **provisoires, non mesurées** : moins de 64 Mio de RSS au repos, et moins
de 128 Mio avec deux transferts simultanés de fichiers de 1 Gio. Ces cibles
devront être validées sur le serveur, en distinguant RSS du processus, mémoire
des services annexes et cache disque du système. Aucun chiffre de performance
n'est annoncé par ce socle.

## Intégrité et sécurité avant usage réel

Le stockage devra isoler les utilisateurs, refuser les traversées de chemins et
traiter les liens symboliques explicitement. Une écriture devra utiliser un
fichier temporaire puis un remplacement atomique, avec une stratégie cohérente
entre fichier et transaction SQLite, y compris en cas d'arrêt brutal.

Les comptes locaux et jetons d'application devront être révocables. Les mots de
passe seront hachés avec un algorithme adapté et une concurrence bornée. Les
journaux ne devront pas exposer de mots de passe, jetons ou noms de fichiers
privés.

Le socle écoute uniquement en local et ne contient aucune route de fichiers. Une
utilisation distante exigera HTTPS et une authentification opérationnelle.

La sauvegarde devra couvrir **les fichiers et les métadonnées SQLite**, avec une
procédure de restauration testée. Copier une base ouverte sans sa stratégie de
sauvegarde n'est pas une procédure suffisante.

## Livraison visée

Un binaire Linux et un répertoire de frontend compilé, derrière un reverse proxy
HTTPS si l'accès est distant. Rust, Node, npm et Vite ne seront pas nécessaires
à l'exécution. L'unité systemd, les sauvegardes et le packaging seront ajoutés
quand le stockage sera utilisable, sans imposer Docker pour démarrer.
