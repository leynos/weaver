# Weaver CLI message catalogue for French (fr).
# Source: crates/weaver-cli/locales/en-US/messages.ftl.
# Status: draft translation prepared from the en-US source. Native-speaker
# review has not been recorded; see docs/translators-guide.md.

# Bloc d'aide à l'invocation nue affiché lorsque weaver est exécuté sans argument.
weaver-bare-help-command-domain-required = le domaine de commande doit être fourni
weaver-bare-help-usage = Utilisation : weaver <DOMAIN> <OPERATION> [ARG]...
weaver-bare-help-header = Domaines :
weaver-bare-help-domain-observe = observe   Interroger la structure et les relations du code
weaver-bare-help-domain-act = act       Effectuer des modifications du code
weaver-bare-help-domain-verify = verify    Valider l'exactitude du code
weaver-bare-help-pointer = Exécutez 'weaver --help' pour plus d'informations.

# Instructions de domaine lors de la vérification préalable pour les domaines inconnus ou les opérations manquantes.
weaver-domain-guidance-missing-operation-error = une opération est requise pour le domaine '{$domain}'
weaver-domain-guidance-unknown-domain-error = domaine inconnu '{$domain}'
weaver-domain-guidance-available-operations = Opérations disponibles :
weaver-domain-guidance-valid-domains = Domaines valides : {$domains}
weaver-domain-guidance-did-you-mean-domain = Vouliez-vous dire '{$suggested_domain}' ?
weaver-domain-guidance-help-hint = Exécutez 'weaver {$domain} {$hint_operation} --help' pour obtenir les détails de l'opération.
weaver-domain-guidance-help-hint-unknown-domain = Exécutez 'weaver {$hint_domain} {$hint_operation} --help' pour obtenir les détails de l'opération.

# Métadonnées récursives des commandes utilisées par l'aide et le rendu de la page de manuel.
weaver-command-root = Outil d'intelligence sémantique du code pour interroger, modifier et valider le code
weaver-command-definitions = Interroger les définitions de symboles
weaver-command-definitions-get = Renvoie l'emplacement de la définition pour une position dans le code source
weaver-command-definitions-get-uri = L'URI du document contenant la position de référence
weaver-command-definitions-get-position = La position line:column (indexée à partir de 1) à résoudre
weaver-command-daemon = Exécute les commandes de cycle de vie du démon
weaver-command-daemon-start = Démarre le démon et attend qu'il soit prêt
weaver-command-daemon-stop = Arrête le démon proprement
weaver-command-daemon-status = Affiche les informations de santé du démon
weaver-command-domain-operation = Transmet un domaine et une opération hérités au démon
weaver-command-domain-observe = Interroger la structure et les relations du code
weaver-command-domain-act = Effectuer des modifications du code
weaver-command-domain-verify = Valider l'exactitude du code
weaver-doc-heading-name = NOM
weaver-doc-heading-synopsis = SYNOPSIS
weaver-doc-heading-description = DESCRIPTION
weaver-doc-heading-options = OPTIONS
weaver-doc-heading-environment = ENVIRONNEMENT
weaver-doc-heading-files = FICHIERS
weaver-doc-heading-precedence = PRIORITÉ
weaver-doc-heading-exit-status = CODE DE SORTIE
weaver-doc-heading-examples = EXEMPLES
weaver-doc-heading-see-also = VOIR AUSSI
weaver-doc-heading-commands = COMMANDES
