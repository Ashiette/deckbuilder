<?php
// Khonsu sync server settings. Copy this file to config.php (same folder) and set your token.
return [
    // The secret the app sends, at least 16 characters: letters and digits, no spaces.
    // Open the server's address in a browser to get a freshly generated one.
    'token' => '',

    // Where the data is kept. The default "data" folder next to this file is protected on Apache
    // hosts; a folder outside the website (if your host has one) is even better, for example
    // dirname(__DIR__) . '/khonsu-data'
    'data' => __DIR__ . '/data',

    // Daily copies of the data kept (in data/backups).
    'backup_days' => 14,
];
