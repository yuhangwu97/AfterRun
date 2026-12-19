// No shell, redirect, cookie jar or shared session. The only callers supply
// a validated endpoint, a short-lived optional bearer and an aggregate report.
#include <curl/curl.h>
#include <pthread.h>
#include <stdint.h>
#include <string.h>

static pthread_once_t init_once = PTHREAD_ONCE_INIT;
static CURLcode init_code;
static void init_client(void) {
    init_code = curl_global_init(CURL_GLOBAL_DEFAULT);
}

struct response {
    unsigned char *data;
    size_t size;
    size_t limit;
};

static size_t collect(char *ptr, size_t width, size_t count, void *userdata) {
    struct response *reply = userdata;
    if (width && count > (reply->limit - reply->size) / width) return 0;
    size_t length = width * count;
    memcpy(reply->data + reply->size, ptr, length);
    reply->size += length;
    return length;
}

long ar_model_post(const char *endpoint, const char *auth, const char *body,
                   unsigned char *output, size_t capacity, size_t *length) {
    if (pthread_once(&init_once, init_client) || init_code != CURLE_OK) return -1;
    CURL *handle = curl_easy_init();
    if (!handle) return -1;
    struct response reply = {output, 0, capacity};
    long status = -1;
    struct curl_slist *headers = curl_slist_append(NULL, "Content-Type: application/json");
    if (!headers) goto done;
    if (*auth) {
        struct curl_slist *with_key = curl_slist_append(headers, auth);
        if (!with_key) goto done;
        headers = with_key;
    }
#define OPTION(name, val) if (curl_easy_setopt(handle, name, val) != CURLE_OK) goto done
    OPTION(CURLOPT_URL, endpoint);
    OPTION(CURLOPT_POSTFIELDS, body);
    OPTION(CURLOPT_HTTPHEADER, headers);
    OPTION(CURLOPT_FOLLOWLOCATION, 0L);
    OPTION(CURLOPT_NOSIGNAL, 1L);
    OPTION(CURLOPT_NOPROXY, "*");
    OPTION(CURLOPT_CONNECTTIMEOUT, 8L);
    OPTION(CURLOPT_TIMEOUT, 75L);
    OPTION(CURLOPT_WRITEFUNCTION, collect);
    OPTION(CURLOPT_WRITEDATA, &reply);
#undef OPTION
    CURLcode rc = curl_easy_perform(handle);
    if (rc == CURLE_OK) {
        curl_easy_getinfo(handle, CURLINFO_RESPONSE_CODE, &status);
        *length = reply.size;
    } else if (rc == CURLE_OPERATION_TIMEDOUT) {
        status = -2;
    } else if (rc == CURLE_WRITE_ERROR) {
        status = -3;
    }
done:
    curl_easy_cleanup(handle);
    curl_slist_free_all(headers);
    return status;
}
