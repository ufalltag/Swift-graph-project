// query-call.c | Автор: ufalltag | Создан: 2026-12-10
#include "indexstore.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static bool print_start(void *context, indexstore_occurrence_t occurrence) {
    unsigned line, column;
    indexstore_occurrence_get_line_col(occurrence, &line, &column);
    if (line != *(unsigned *)context) return true;
    indexstore_symbol_t symbol = indexstore_occurrence_get_symbol(occurrence);
    indexstore_string_ref_t name = indexstore_symbol_get_name(symbol);
    indexstore_string_ref_t usr = indexstore_symbol_get_usr(symbol);
    if (name.length == 7 && !memcmp(name.data, "start()", 7)) {
        printf("%u:%u %.*s %.*s roles=%llu\n", line, column, (int)name.length, name.data,
               (int)usr.length, usr.data, (unsigned long long)indexstore_occurrence_get_roles(occurrence));
    }
    return true;
}

int main(int argc, char **argv) {
    if (argc != 4) return 2;
    indexstore_error_t error = NULL;
    indexstore_t store = indexstore_store_create(argv[1], &error);
    if (!store) return 3;
    indexstore_record_reader_t record = indexstore_record_reader_create(store, argv[2], &error);
    if (!record) return 4;
    unsigned line = (unsigned)strtoul(argv[3], NULL, 10);
    bool ok = indexstore_record_reader_occurrences_apply_f(record, &line, print_start);
    indexstore_record_reader_dispose(record);
    indexstore_store_dispose(store);
    return ok ? 0 : 5;
}
