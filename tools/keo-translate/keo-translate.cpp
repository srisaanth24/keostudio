// Runs a translation model for KEO Studio, on this computer only.
//   keo-translate <model.gguf> <threads>
// Each request on standard input is a line with the number of bytes, then that many bytes of text (what to ask the model).
// Each answer on standard output has the same form. "ready" is printed once, when the model is loaded. It ends when the input ends.
#include "llama.h"
#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <iostream>
#include <string>
#include <vector>
#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#define NOMINMAX
#include <windows.h>
#endif

static const int ROOM = 4096;

static bool feed(llama_context * ctx, llama_batch_ext * b, const llama_token * t, int n, int at) {
    llama_batch_ext_clear(b);
    for (int i = 0; i < n; i++) {
        const int k = llama_batch_ext_add_token(b, 0, t[i]);
        if (k < 0) return false;
        llama_pos p = at + i;
        llama_batch_ext_set_pos(b, k, &p);
        llama_batch_ext_set_output_logits(b, k, i == n - 1);
    }
    return llama_process(ctx, LLAMA_PROCESS_TYPE_DECODE, b) == 0;
}

static std::string answer(llama_model * model, llama_context * ctx, llama_batch_ext * b, llama_sampler * pick, const std::string & ask) {
    const llama_vocab * v = llama_model_get_vocab(model);
    const llama_chat_message m = { "user", ask.c_str() };
    std::string s(ask.size() * 2 + 512, '\0');
    const int len = llama_chat_apply_template(llama_model_chat_template(model, nullptr), &m, 1, true, &s[0], (int) s.size());
    if (len < 0 || len > (int) s.size()) return "";
    s.resize(len);
    const int n = -llama_tokenize(v, s.c_str(), (int) s.size(), nullptr, 0, true, true);
    if (n <= 0 || n > ROOM / 2) return "";
    std::vector<llama_token> t(n);
    llama_tokenize(v, s.c_str(), (int) s.size(), t.data(), n, true, true);
    llama_memory_clear(llama_get_memory(ctx), true);
    llama_sampler_reset(pick);
    std::string out;
    // Prompts go in pieces of 512, the size of a batch.
    for (int i = 0; i < n; i += 512) if (!feed(ctx, b, t.data() + i, std::min(512, n - i), i)) return "";
    // Indian scripts take several tokens for one letter, but an answer never needs more than this.
    const int most = std::min(ROOM - n - 1, 64 + n * 4);
    for (int i = 0; i < most; i++) {
        llama_token id = llama_sampler_sample(pick, ctx, -1);
        if (llama_vocab_is_eog(v, id)) break;
        char buf[256];
        const int k = llama_token_to_piece(v, id, buf, sizeof buf, 0, false);
        if (k > 0) out.append(buf, k);
        if (!feed(ctx, b, &id, 1, n + i)) break;
    }
    return out;
}

static int run(const char * path, int threads) {
    llama_log_set([](ggml_log_level l, const char * t, void *) { if (l == GGML_LOG_LEVEL_ERROR) fputs(t, stderr); }, nullptr);
    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 99;
    llama_model * model = llama_model_load_from_file(path, mp);
    if (!model) { fputs("The translation model could not be opened\n", stderr); return 2; }
    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = ROOM; cp.n_batch = 512; cp.n_ubatch = 512; cp.n_threads = threads; cp.n_threads_batch = threads; cp.no_perf = true;
    llama_context * ctx = llama_init_from_model(model, cp);
    if (!ctx) { fputs("Not enough memory for the translation model\n", stderr); return 3; }
    llama_batch_ext * b = llama_batch_ext_init(ctx);
    // The same words always give the same translation.
    llama_sampler * pick = llama_sampler_chain_init(llama_sampler_chain_default_params());
    llama_sampler_chain_add(pick, llama_sampler_init_greedy());
    puts("ready"); fflush(stdout);
    std::string line;
    while (std::getline(std::cin, line)) {
        const long n = strtol(line.c_str(), nullptr, 10);
        if (n <= 0 || n > 65536) break;
        std::string ask(n, '\0');
        if (!std::cin.read(&ask[0], n)) break;
        const std::string a = answer(model, ctx, b, pick, ask);
        printf("%zu\n", a.size()); fwrite(a.data(), 1, a.size(), stdout); fflush(stdout);
    }
    llama_sampler_free(pick); llama_batch_ext_free(b); llama_free(ctx); llama_model_free(model); llama_backend_free();
    return 0;
}

int main(int argc, char ** argv) {
    if (argc < 3) { fputs("keo-translate <model.gguf> <threads>\n", stderr); return 1; }
    const int threads = std::max(1, atoi(argv[2]));
#ifdef _WIN32
    _setmode(_fileno(stdin), _O_BINARY); _setmode(_fileno(stdout), _O_BINARY);
    // Folder names can have letters outside the system's own alphabet, so the path is read again as Unicode.
    int n = 0; LPWSTR * w = CommandLineToArgvW(GetCommandLineW(), &n);
    std::string path(WideCharToMultiByte(CP_UTF8, 0, w[1], -1, nullptr, 0, nullptr, nullptr), '\0');
    WideCharToMultiByte(CP_UTF8, 0, w[1], -1, &path[0], (int) path.size(), nullptr, nullptr);
    return run(path.c_str(), threads);
#else
    return run(argv[1], threads);
#endif
}
