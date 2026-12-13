#include <stddef.h>
#include <stdint.h>

// The buffer is borrowed until the sink returns. NULL means an acknowledged
// callback without a presentation, not a request to reuse the previous pixels.
typedef int32_t (*NuisWindowSink)(void *, size_t sequence, size_t width, size_t height,
                                  const uint8_t *rgba, size_t length);
typedef struct NuisWindowReader NuisWindowReader;
enum { NUIS_WINDOW_OPEN = 0, NUIS_WINDOW_EVENT = 1, NUIS_WINDOW_CLOSE = 2 };
enum { NUIS_WINDOW_ACK_EOF = 2 }; // No complete acknowledgement; inspect process exit.
// Sink results: 0 = consumed, 1 = rejected, 2 = late frame drained without display.
enum { NUIS_WINDOW_SINK_DRAINED = 2 };
enum { NUIS_WINDOW_EXPORT = 3, NUIS_EXPORT_EMPTY = 3, NUIS_EXPORT_WRITE_FAILED = 4 };
int32_t nuis_native_window_export(NuisWindowReader *, const char *new_file);
// Drive from one serial worker. Close drains trailing diagnostics to EOF;
// the launcher exit status is checked separately.
NuisWindowReader *nuis_native_window_reader_new(int32_t fd, size_t *event_limit);
// Open is reserved by new. Reserve before each event write, never for export/close.
int32_t nuis_native_window_prepare_event(NuisWindowReader *);
size_t nuis_native_window_input_limit(void);
int32_t nuis_native_window_reader_ack(NuisWindowReader *, int32_t phase, void *context,
                                      NuisWindowSink sink);
void nuis_native_window_reader_free(NuisWindowReader *);
// Borrowed packed, unpremultiplied RGBA8; refuses to replace an existing path.
int32_t nuis_save_presented_rgba8_ppm(size_t width, size_t height, const uint8_t *rgba,
                                      size_t length, const char *output_path);
