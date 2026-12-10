/**
 * Rizki Motor — backend sinkronisasi lewat Google Spreadsheet.
 *
 * Pasang skrip ini di Spreadsheet (Extensions > Apps Script), isi Script
 * Property TOKEN, lalu Deploy > New deployment > Web app:
 *   Execute as   : Me
 *   Who has access: Anyone
 * Salin URL /exec ke aplikasi: Pengaturan > Database > Google Sheets.
 *
 * Sheet `events` adalah sumber kebenaran. Sheet per entitas (sales, products,
 * ...) adalah salinan yang mudah dibaca; jangan mengubahnya secara manual.
 */

const TOKEN_PROPERTY = 'TOKEN';
const EVENTS_SHEET = 'events';
const EVENTS_HEADERS = [
  'id',
  'store_id',
  'device_id',
  'entity',
  'row_id',
  'op',
  'payload',
  'created_at',
  'server_at',
];

const ENTITY_COLUMNS = {
  store_profile: ['id', 'store_name', 'store_address', 'store_phone', 'receipt_footer'],
  users: ['id', 'username', 'name', 'password_hash', 'role', 'active', 'created_at', 'avatar'],
  categories: ['id', 'name', 'parent_id'],
  products: [
    'id', 'code', 'name', 'second_name', 'description', 'image', 'category_id',
    'cost_price', 'sell_price', 'reseller_price', 'stock', 'stock_base',
    'min_stock', 'active', 'updated_at',
  ],
  customers: ['id', 'name', 'phone', 'address', 'note', 'active', 'created_at', 'updated_at'],
  purchase_orders: [
    'id', 'number', 'supplier_name', 'supplier_phone', 'supplier_address',
    'order_date', 'note', 'status', 'total', 'created_at', 'updated_at', 'received_at',
  ],
  sales: [
    'id', 'invoice', 'cashier_id', 'cashier_name', 'customer_id', 'subtotal',
    'discount', 'total', 'paid', 'change', 'method', 'payment_method',
    'price_type', 'note', 'created_at',
  ],
  debts: [
    'id', 'transaction_id', 'customer_id', 'amount', 'paid', 'status',
    'due_date', 'created_at', 'updated_at',
  ],
  sale_items: ['id', 'sale_id', 'product_id', 'code', 'name', 'price', 'qty', 'line_total'],
  purchase_order_items: [
    'id', 'purchase_id', 'product_id', 'code', 'name', 'qty', 'cost_price', 'line_total',
  ],
  stock_movements: [
    'id', 'product_id', 'change', 'stock_after', 'note', 'user_name', 'created_at',
  ],
};

function doPost(e) {
  try {
    if (!e || !e.postData || !e.postData.contents) {
      return reply({ ok: false, message: 'Body permintaan kosong.' });
    }
    const body = JSON.parse(e.postData.contents);
    const token = PropertiesService.getScriptProperties().getProperty(TOKEN_PROPERTY);
    if (!token) {
      return reply({ ok: false, message: 'Script Property TOKEN belum diisi.' });
    }
    if (String(body.token || '') !== token) {
      return reply({ ok: false, message: 'Token Apps Script salah.' });
    }
    switch (body.action) {
      case 'ping':
        return reply(ping(body));
      case 'push':
        return reply(push(body));
      case 'pull':
        return reply(pull(body));
      default:
        return reply({ ok: false, message: 'Aksi tidak dikenal: ' + String(body.action) });
    }
  } catch (err) {
    return reply({
      ok: false,
      message: 'Kesalahan skrip: ' + (err && err.message ? err.message : String(err)),
    });
  }
}

/** Jalankan sekali dari editor untuk membuat semua sheet. */
function siapkan() {
  eventsSheet();
  Object.keys(ENTITY_COLUMNS).forEach(function (name) {
    entitySheet(name, ENTITY_COLUMNS[name]);
  });
}

function reply(payload) {
  return ContentService.createTextOutput(JSON.stringify(payload)).setMimeType(
    ContentService.MimeType.JSON,
  );
}

function eventsSheet() {
  const ss = SpreadsheetApp.getActiveSpreadsheet();
  let sheet = ss.getSheetByName(EVENTS_SHEET);
  if (!sheet) {
    sheet = ss.insertSheet(EVENTS_SHEET);
  }
  if (sheet.getLastRow() === 0) {
    sheet.getRange(1, 1, 1, EVENTS_HEADERS.length).setValues([EVENTS_HEADERS]);
    sheet.setFrozenRows(1);
  }
  return sheet;
}

function entitySheet(name, columns) {
  const ss = SpreadsheetApp.getActiveSpreadsheet();
  let sheet = ss.getSheetByName(name);
  if (!sheet) {
    sheet = ss.insertSheet(name);
  }
  if (sheet.getLastRow() === 0) {
    sheet.getRange(1, 1, 1, columns.length).setValues([columns]);
    sheet.setFrozenRows(1);
  }
  return sheet;
}

function ping(body) {
  eventsSheet();
  const storeId = String(body.storeId || '');
  let hasUsers = false;
  if (storeId) {
    const sheet = eventsSheet();
    const last = sheet.getLastRow();
    if (last > 1) {
      const values = sheet.getRange(2, 1, last - 1, EVENTS_HEADERS.length).getValues();
      hasUsers = values.some(function (row) {
        return String(row[1]) === storeId && String(row[3]) === 'users' && String(row[5]) === 'upsert';
      });
    }
  }
  return { ok: true, schemaReady: true, hasUsers: hasUsers };
}

function push(body) {
  const events = Array.isArray(body.events) ? body.events : [];
  if (!events.length) {
    return { ok: true, accepted: 0 };
  }
  const lock = LockService.getScriptLock();
  lock.waitLock(30000);
  try {
    const sheet = eventsSheet();
    const last = sheet.getLastRow();
    const known = new Set();
    if (last > 1) {
      sheet
        .getRange(2, 1, last - 1, 1)
        .getValues()
        .forEach(function (row) {
          known.add(String(row[0]));
        });
    }
    const now = new Date().toISOString();
    const rows = [];
    const accepted = [];
    events.forEach(function (ev) {
      const id = String(ev.id || '');
      if (!id || known.has(id)) {
        return;
      }
      known.add(id);
      rows.push([
        id,
        String(ev.storeId || ''),
        String(ev.deviceId || ''),
        String(ev.entity || ''),
        ev.rowId || 0,
        String(ev.op || 'upsert'),
        JSON.stringify(ev.payload || {}),
        String(ev.createdAt || now),
        now,
      ]);
      accepted.push(ev);
    });
    if (rows.length) {
      sheet.getRange(last + 1, 1, rows.length, EVENTS_HEADERS.length).setValues(rows);
    }
    writeEntities(accepted);
    return { ok: true, accepted: rows.length };
  } finally {
    lock.releaseLock();
  }
}

function writeEntities(events) {
  const byEntity = {};
  events.forEach(function (ev) {
    const name = String(ev.entity || '');
    if (!ENTITY_COLUMNS[name]) {
      return;
    }
    byEntity[name] = byEntity[name] || [];
    byEntity[name].push(ev);
  });
  Object.keys(byEntity).forEach(function (name) {
    const columns = ENTITY_COLUMNS[name];
    const sheet = entitySheet(name, columns);
    const last = sheet.getLastRow();
    const ids =
      last > 1
        ? sheet
            .getRange(2, 1, last - 1, 1)
            .getValues()
            .map(function (row) {
              return String(row[0]);
            })
        : [];
    const index = {};
    ids.forEach(function (id, i) {
      index[id] = i + 2;
    });
    const deletes = [];
    byEntity[name].forEach(function (ev) {
      const payload = ev.payload || {};
      const id = String(payload.id !== undefined ? payload.id : ev.rowId);
      if (ev.op === 'delete') {
        if (index[id]) {
          deletes.push(index[id]);
        }
        return;
      }
      const values = columns.map(function (column) {
        return toCell(payload[column]);
      });
      if (index[id]) {
        sheet.getRange(index[id], 1, 1, columns.length).setValues([values]);
      } else {
        sheet.appendRow(values);
        index[id] = sheet.getLastRow();
      }
    });
    deletes
      .sort(function (a, b) {
        return b - a;
      })
      .forEach(function (row) {
        sheet.deleteRow(row);
      });
  });
}

function toCell(value) {
  if (value === null || value === undefined) {
    return '';
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return value;
}

function pull(body) {
  const sheet = eventsSheet();
  const last = sheet.getLastRow();
  if (last <= 1) {
    return { ok: true, events: [] };
  }
  const values = sheet.getRange(2, 1, last - 1, EVENTS_HEADERS.length).getValues();
  const storeId = String(body.storeId || '');
  const deviceId = String(body.deviceId || '');
  const includeOwn = Boolean(body.includeOwn);
  const limit = Math.min(Math.max(Number(body.limit) || 200, 1), 500);
  const cursor = String(body.cursor || '');
  const separator = cursor.indexOf('|');
  const cursorAt = separator >= 0 ? cursor.slice(0, separator) : cursor;
  const cursorId = separator >= 0 ? cursor.slice(separator + 1) : '';
  const events = [];
  values.forEach(function (row) {
    if (String(row[1]) !== storeId) {
      return;
    }
    if (!includeOwn && String(row[2]) === deviceId) {
      return;
    }
    const serverAt = String(row[8]);
    if (cursor) {
      if (serverAt < cursorAt) {
        return;
      }
      if (serverAt === cursorAt && cursorId && String(row[0]) <= cursorId) {
        return;
      }
    }
    events.push({
      id: String(row[0]),
      entity: String(row[3]),
      op: String(row[5]),
      payload: parsePayload(row[6]),
      deviceId: String(row[2]),
      serverAt: serverAt,
    });
  });
  events.sort(function (a, b) {
    if (a.serverAt === b.serverAt) {
      return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
    }
    return a.serverAt < b.serverAt ? -1 : 1;
  });
  return { ok: true, events: events.slice(0, limit) };
}

function parsePayload(raw) {
  try {
    return JSON.parse(raw);
  } catch (err) {
    return {};
  }
}
