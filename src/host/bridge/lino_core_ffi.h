#pragma once

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

bool lino_core_init(const char* resources_dir, const char* data_dir);
void lino_core_shutdown(void);

char* lino_core_build_kernel_config_json(
    const char* space_uuid,
    const char* env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting);

bool lino_core_should_block_url(
    const char* request_url,
    const char* source_url,
    const char* resource_type,
    const char* privacy_settings_json);

char* lino_core_sanitize_url(const char* raw_url);

char* lino_core_ensure_space_proxy_json(
    const char* space_uuid,
    const char* env_settings_json);

char* lino_core_parse_proxy_subscription_json(const char* raw_payload);
char* lino_core_parse_userscript_meta_json(const char* source);
char* lino_core_import_bookmarks_html_json(const char* html);
char* lino_core_import_passwords_csv_json(const char* csv_text);
uint32_t lino_core_rotate_fp_seed(void);

void lino_core_string_free(char* ptr);

#ifdef __cplusplus
}
#endif
