<?php
/*
 * Khonsu sync server for ordinary web hosts: PHP 8.1 or later with SQLite (pdo_sqlite).
 *
 * The same server as the Linux program in server/ (same requests, same answers, same rules),
 * written in plain PHP so that it can be uploaded to any web host. The rules it follows are
 * those of sync-core/src/lib.rs: change one, change the other.
 *
 *   GET  /status                      {"protocol", "seq", "records"}
 *   POST /push                        a device's changes; for each, accepted / replaced / rejected
 *   GET  /pull?since=N&device=ID      every record changed after N by the other devices
 *   GET  /                            a page for people (is it set up correctly?)
 *
 * Every request but the page needs the token: "Authorization: Bearer <token>" or "X-Khonsu-Token".
 * Settings: config.php (copy config.example.php). Licence: GPL-3.0-or-later.
 */

declare(strict_types=1);

const PROTOCOL = 1;
const VERSION = '0.1.0';

// Numbers written back exactly as received, whatever the host's php.ini says.
ini_set('serialize_precision', '-1');

// --- Small helpers -----------------------------------------------------------------------------

function answer_text(int $code, string $text): never
{
    http_response_code($code);
    header('Content-Type: text/plain; charset=utf-8');
    echo $text;
    exit;
}

/** JSON as the Rust server writes it: 2.0 stays 2.0, {} stays {}, no escaped slashes. */
function json(mixed $value): string
{
    return json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR);
}

function answer_json(mixed $value): never
{
    header('Content-Type: application/json');
    echo json($value);
    exit;
}

/** The part of the address after this folder: "/status", "/push", "/pull" or "/". */
function route(): string
{
    $path = $_SERVER['PATH_INFO'] ?? '';
    if ($path === '') {
        $uri = (string) parse_url($_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH);
        $script = $_SERVER['SCRIPT_NAME'] ?? '/index.php';
        $base = rtrim(str_replace('\\', '/', dirname($script)), '/');
        $path = str_starts_with($uri, $base) ? substr($uri, strlen($base)) : $uri;
        if (str_starts_with($path, '/' . basename($script))) {
            $path = substr($path, strlen(basename($script)) + 1);
        }
    }
    return '/' . trim($path, '/');
}

function given_token(): string
{
    foreach (['HTTP_AUTHORIZATION', 'REDIRECT_HTTP_AUTHORIZATION'] as $k) {
        $v = $_SERVER[$k] ?? '';
        if (str_starts_with($v, 'Bearer ')) {
            return substr($v, 7);
        }
    }
    if (function_exists('getallheaders')) {
        foreach (getallheaders() as $k => $v) {
            if (strtolower($k) === 'authorization' && str_starts_with($v, 'Bearer ')) {
                return substr($v, 7);
            }
        }
    }
    return $_SERVER['HTTP_X_KHONSU_TOKEN'] ?? '';
}

// --- Settings and storage ----------------------------------------------------------------------

/** The settings, or a list of what is wrong with them. */
function settings(): array
{
    $problems = [];
    $file = __DIR__ . '/config.php';
    $config = is_file($file) ? require $file : null;
    if (!is_array($config)) {
        $problems[] = 'config.php is missing: copy config.example.php to config.php and set a token in it.';
        $config = [];
    }
    $token = trim((string) ($config['token'] ?? ''));
    if (is_file($file) && strlen($token) < 16) {
        $problems[] = 'The token in config.php must be at least 16 characters.';
    }
    if (!extension_loaded('pdo_sqlite')) {
        $problems[] = 'This host\'s PHP has no SQLite (pdo_sqlite): turn it on in the host\'s panel, or ask the host.';
    }
    $data = rtrim((string) ($config['data'] ?? __DIR__ . '/data'), '/');
    if (!is_dir($data) && !@mkdir($data, 0700, true)) {
        $problems[] = "The data folder ($data) does not exist and cannot be created.";
    } elseif (!is_writable($data)) {
        $problems[] = "PHP cannot write in the data folder ($data): give it write permission (755 or 775).";
    }
    return [
        'token' => $token,
        'data' => $data,
        'backup_days' => max(1, (int) ($config['backup_days'] ?? 14)),
        'problems' => $problems,
    ];
}

/** The database file. Its name comes from the token, so it cannot be guessed and downloaded
 *  where the host ignores .htaccess. A new token starts an empty server: the devices notice
 *  and send their data again. */
function db_path(array $s): string
{
    return $s['data'] . '/khonsu-' . substr(hash('sha256', 'khonsu-sync|' . $s['token']), 0, 16) . '.sqlite';
}

function open_db(array $s): PDO
{
    $db = new PDO('sqlite:' . db_path($s), null, null, [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]);
    $db->exec('PRAGMA busy_timeout = 15000');
    $db->exec('CREATE TABLE IF NOT EXISTS record (
                   tbl    TEXT NOT NULL,
                   uid    TEXT NOT NULL,
                   seq    INTEGER NOT NULL,
                   at     INTEGER NOT NULL,
                   device TEXT NOT NULL,
                   data   TEXT,
                   PRIMARY KEY (tbl, uid)
               )');
    $db->exec('CREATE INDEX IF NOT EXISTS record_seq ON record (seq)');
    $db->exec('CREATE TABLE IF NOT EXISTS device (id TEXT PRIMARY KEY, name TEXT NOT NULL)');
    return $db;
}

function current_seq(PDO $db): int
{
    return (int) $db->query('SELECT COALESCE(MAX(seq), 0) FROM record')->fetchColumn();
}

/** One copy of the database a day, the last `backup_days` kept. */
function daily_backup(PDO $db, array $s): void
{
    $dir = $s['data'] . '/backups';
    $file = $dir . '/' . basename(db_path($s), '.sqlite') . '-' . gmdate('Y-m-d') . '.sqlite';
    if (is_file($file) || (!is_dir($dir) && !@mkdir($dir, 0700))) {
        return;
    }
    try {
        $db->exec('VACUUM INTO ' . $db->quote($file));
    } catch (PDOException) {
        @copy(db_path($s), $file); // SQLite older than 3.27
    }
    $old = glob($dir . '/' . basename(db_path($s), '.sqlite') . '-*.sqlite') ?: [];
    sort($old);
    foreach (array_slice($old, 0, max(0, count($old) - $s['backup_days'])) as $f) {
        @unlink($f);
    }
}

// --- The sync rules (as in sync-core) ----------------------------------------------------------

/** A change as the wire carries it: table, uid, data (null = deleted), at, device. */
function change_of(array $row): array
{
    return [
        'table' => $row['tbl'],
        'uid' => $row['uid'],
        'data' => $row['data'] === null ? null : json_decode($row['data'], false, 512, JSON_THROW_ON_ERROR),
        'at' => (int) $row['at'],
        'device' => $row['device'],
    ];
}

/** Latest change wins; at the same millisecond, the device ID decides (as in sync-core). */
function beats(int $at_a, string $dev_a, int $at_b, string $dev_b): bool
{
    return $at_a !== $at_b ? $at_a > $at_b : strcmp($dev_a, $dev_b) > 0;
}

function push(PDO $db, array $s): never
{
    $raw = file_get_contents('php://input');
    try {
        $req = json_decode((string) $raw, false, 512, JSON_THROW_ON_ERROR);
    } catch (JsonException $e) {
        answer_text(400, 'the request is not JSON: ' . $e->getMessage());
    }
    if (!is_object($req) || !isset($req->protocol, $req->device, $req->device_name, $req->last_pull, $req->changes)
        || !is_array($req->changes)) {
        answer_text(422, 'the request lacks protocol, device, device_name, last_pull or changes');
    }
    if ((int) $req->protocol !== PROTOCOL) {
        answer_text(409, "the app speaks sync version {$req->protocol}, the server " . PROTOCOL . ': update both');
    }
    $device = (string) $req->device;
    $last_pull = (int) $req->last_pull;
    foreach ($req->changes as $ch) {
        if (!is_object($ch) || !is_string($ch->table ?? null) || !is_string($ch->uid ?? null) || !is_int($ch->at ?? null)
            || !is_string($ch->device ?? null) || !property_exists($ch, 'data')) {
            answer_text(422, 'a change lacks table, uid, data, at or device');
        }
    }

    daily_backup($db, $s);
    $db->exec('BEGIN IMMEDIATE');
    try {
        $db->prepare('INSERT INTO device (id, name) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET name = excluded.name')
            ->execute([$device, (string) $req->device_name]);
        $name = $db->prepare('SELECT name FROM device WHERE id = ?');
        $name_of = function (string $id) use ($name): string {
            $name->execute([$id]);
            $n = $name->fetchColumn();
            return $n === false ? 'another device' : (string) $n;
        };
        $get = $db->prepare('SELECT tbl, uid, seq, at, device, data FROM record WHERE tbl = ? AND uid = ?');
        $put = $db->prepare('INSERT OR REPLACE INTO record (tbl, uid, seq, at, device, data) VALUES (?, ?, ?, ?, ?, ?)');
        $seq = current_seq($db);
        $results = [];
        $conflicts = 0;
        foreach ($req->changes as $ch) {
            $get->execute([$ch->table, $ch->uid]);
            $cur = $get->fetch(PDO::FETCH_ASSOC);
            $get->closeCursor();
            $result = ['table' => $ch->table, 'uid' => $ch->uid];
            if ($cur === false || (int) $cur['seq'] <= $last_pull || $cur['device'] === $device) {
                // New, or the device had received the current version (or made it): a plain update.
                $result['outcome'] = 'accepted';
            } elseif (beats((int) $cur['at'], $cur['device'], $ch->at, $ch->device)) {
                // Both changed it without seeing the other's change, and the stored one is later.
                $result += ['outcome' => 'rejected', 'by_device' => $name_of($cur['device']), 'at' => (int) $cur['at'], 'winner' => change_of($cur)];
            } else {
                $result += ['outcome' => 'replaced', 'by_device' => $name_of($cur['device']), 'at' => (int) $cur['at']];
            }
            if ($result['outcome'] !== 'rejected') {
                $seq++;
                $put->execute([$ch->table, $ch->uid, $seq, $ch->at, $ch->device, $ch->data === null ? null : json($ch->data)]);
            }
            if ($result['outcome'] !== 'accepted') {
                $conflicts++;
            }
            $results[] = $result;
        }
        $db->exec('COMMIT');
    } catch (Throwable $e) {
        $db->exec('ROLLBACK');
        error_log('khonsu-sync: push failed: ' . $e->getMessage());
        answer_text(500, 'the server could not save: ' . $e->getMessage());
    }
    answer_json(['results' => $results, 'seq' => $seq]);
}

/** Records changed after `since` by other devices, oldest first. Written as it is read, so a
 *  first pull of a whole collection does not need much memory. */
function pull(PDO $db): never
{
    $since = (int) ($_GET['since'] ?? -1);
    $device = $_GET['device'] ?? null;
    if ($since < 0 || !is_string($device)) {
        answer_text(400, 'pull needs ?since=N&device=ID');
    }
    $db->exec('BEGIN');
    $seq = current_seq($db);
    $rows = $db->prepare('SELECT tbl, uid, seq, at, device, data FROM record
                          WHERE seq > ? AND seq <= ? AND device <> ? ORDER BY seq');
    $rows->execute([$since, $seq, $device]);
    header('Content-Type: application/json');
    echo '{"records":[';
    $first = true;
    while (($row = $rows->fetch(PDO::FETCH_ASSOC)) !== false) {
        echo ($first ? '' : ','), json(['seq' => (int) $row['seq'], 'change' => change_of($row)]);
        $first = false;
    }
    echo '],"seq":', $seq, '}';
    $db->exec('COMMIT');
    exit;
}

function status(PDO $db): never
{
    $records = (int) $db->query('SELECT COUNT(*) FROM record')->fetchColumn();
    answer_json(['protocol' => PROTOCOL, 'seq' => current_seq($db), 'records' => $records]);
}

/** The page shown in a browser: whether the server is ready, and a token to use. */
function page(array $s): never
{
    header('Content-Type: text/html; charset=utf-8');
    header('Cache-Control: no-store');
    $h = fn(string $t) => htmlspecialchars($t, ENT_QUOTES);
    $here = (isset($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off' ? 'https' : 'http') . '://'
        . ($_SERVER['HTTP_HOST'] ?? 'this-host') . rtrim(str_replace('\\', '/', dirname($_SERVER['SCRIPT_NAME'] ?? '/')), '/');
    echo '<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">',
        '<meta name="robots" content="noindex"><title>Khonsu sync server</title>',
        '<style>body{font:16px/1.5 system-ui,sans-serif;max-width:40rem;margin:3rem auto;padding:0 1rem;color:#222}',
        'code{background:#eee;padding:.1em .3em;border-radius:3px;word-break:break-all}.ok{color:#176b2c}.bad{color:#a11}</style></head><body>',
        '<h1>Khonsu sync server</h1>';
    if ($s['problems']) {
        echo '<p class="bad"><strong>Not ready yet:</strong></p><ul>';
        foreach ($s['problems'] as $p) {
            echo '<li>', $h($p), '</li>';
        }
        echo '</ul><p>A new random token you can use in config.php:<br><code>', bin2hex(random_bytes(16)), '</code></p>';
    } else {
        echo '<p class="ok"><strong>Ready.</strong> In the app, Settings › Sync:</p>',
            '<ul><li>Address: <code>', $h($here), '</code></li>',
            '<li>Token: the one in config.php</li></ul>',
            '<p>If the app cannot connect with that address, use <code>', $h($here), '/index.php</code> instead ',
            '(hosts without Apache rewriting).</p>';
        if (!str_starts_with($here, 'https://')) {
            echo '<p class="bad">This page was opened without HTTPS: turn HTTPS on for this site (most hosts offer a free ',
                'certificate) and use the https:// address, or the token travels in clear.</p>';
        }
    }
    echo '<p><small>Version ', VERSION, ', sync version ', PROTOCOL, ', PHP ', $h(PHP_VERSION), '</small></p></body></html>';
    exit;
}

// --- Requests ----------------------------------------------------------------------------------

$s = settings();
$route = route();
if ($route === '/' && ($_SERVER['REQUEST_METHOD'] ?? 'GET') === 'GET') {
    page($s);
}
if ($s['problems']) {
    answer_text(503, 'the sync server is not set up: ' . implode(' ', $s['problems']));
}
if (!hash_equals($s['token'], given_token())) {
    answer_text(401, 'wrong or missing token');
}
try {
    $db = open_db($s);
} catch (PDOException $e) {
    answer_text(500, 'cannot open the database: ' . $e->getMessage());
}
if (!ini_get('zlib.output_compression') && extension_loaded('zlib')) {
    ob_start('ob_gzhandler');
}
match ([$_SERVER['REQUEST_METHOD'] ?? 'GET', $route]) {
    ['GET', '/status'] => status($db),
    ['POST', '/push'] => push($db, $s),
    ['GET', '/pull'] => pull($db),
    default => answer_text(404, 'no such request: ' . $route),
};
