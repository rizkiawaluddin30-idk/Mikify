#include <jni.h>
#include <android/log.h>
#include <linux/usbdevice_fs.h>
#include <sys/ioctl.h>
#include <pthread.h>
#include <unistd.h>
#include <cstring>
#include <vector>
#include <atomic>
#include <mutex>

#define LOG_TAG "MikifyUsbAudio"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace {
constexpr int NUM_URBS = 8;
constexpr int PACKETS_PER_URB = 4;
constexpr size_t RING_CAPACITY = 1024 * 1024; // 1 MB PCM ring buffer

std::atomic<bool> g_running{false};
std::atomic<int64_t> g_played_frames{0};
int g_fd = -1;
int g_iface = -1;
int g_ep_addr = 0;
int g_max_packet = 0;
int g_sample_rate = 48000;
int g_channels = 2;
int g_bytes_per_sample = 2;

std::vector<uint8_t> g_ring(RING_CAPACITY);
std::atomic<size_t> g_write_pos{0};
std::atomic<size_t> g_read_pos{0};
pthread_t g_thread;
bool g_thread_started = false;

size_t ring_available_read() {
    size_t w = g_write_pos.load(std::memory_order_acquire);
    size_t r = g_read_pos.load(std::memory_order_acquire);
    return (w >= r) ? (w - r) : (RING_CAPACITY - r + w);
}

size_t ring_available_write() {
    return RING_CAPACITY - 1 - ring_available_read();
}

void ring_read(uint8_t* dst, size_t len) {
    size_t avail = ring_available_read();
    size_t to_read = (len <= avail) ? len : avail;
    size_t r = g_read_pos.load(std::memory_order_relaxed);
    for (size_t i = 0; i < to_read; ++i) {
        dst[i] = g_ring[(r + i) % RING_CAPACITY];
    }
    if (to_read < len) {
        std::memset(dst + to_read, 0, len - to_read);
    }
    g_read_pos.store((r + to_read) % RING_CAPACITY, std::memory_order_release);
}

void* usb_iso_thread(void*) {
    const int frame_bytes = g_channels * g_bytes_per_sample;
    const int urb_buf_size = PACKETS_PER_URB * g_max_packet;

    std::vector<usbdevfs_urb*> urbs(NUM_URBS, nullptr);
    std::vector<std::vector<uint8_t>> buffers(NUM_URBS, std::vector<uint8_t>(urb_buf_size, 0));

    uint32_t sample_acc = 0;
    auto fill_urb = [&](usbdevfs_urb* urb, uint8_t* buf) {
        int offset = 0;
        for (int p = 0; p < PACKETS_PER_URB; ++p) {
            sample_acc += static_cast<uint32_t>(g_sample_rate);
            int frames = static_cast<int>(sample_acc / 1000);
            sample_acc %= 1000;
            int pkt_len = frames * frame_bytes;
            if (pkt_len > g_max_packet) pkt_len = g_max_packet;
            ring_read(buf + offset, static_cast<size_t>(pkt_len));
            urb->iso_frame_desc[p].length = static_cast<unsigned int>(pkt_len);
            urb->iso_frame_desc[p].actual_length = 0;
            urb->iso_frame_desc[p].status = 0;
            offset += pkt_len;
            g_played_frames.fetch_add(frames, std::memory_order_relaxed);
        }
        urb->buffer_length = offset;
    };

    for (int i = 0; i < NUM_URBS; ++i) {
        size_t sz = sizeof(usbdevfs_urb) + PACKETS_PER_URB * sizeof(usbdevfs_iso_packet_desc);
        auto* urb = reinterpret_cast<usbdevfs_urb*>(std::calloc(1, sz));
        urb->type = USBDEVFS_URB_TYPE_ISO;
        urb->endpoint = static_cast<unsigned char>(g_ep_addr);
        urb->flags = USBDEVFS_URB_ISO_ASAP;
        urb->buffer = buffers[i].data();
        urb->number_of_packets = PACKETS_PER_URB;
        urb->usercontext = reinterpret_cast<void*>(static_cast<intptr_t>(i));
        fill_urb(urb, buffers[i].data());
        urbs[i] = urb;
        if (ioctl(g_fd, USBDEVFS_SUBMITURB, urb) < 0) {
            LOGE("Initial USBDEVFS_SUBMITURB failed");
        }
    }

    while (g_running.load(std::memory_order_acquire)) {
        usbdevfs_urb* reaped = nullptr;
        if (ioctl(g_fd, USBDEVFS_REAPURB, &reaped) < 0) {
            if (!g_running.load(std::memory_order_acquire)) break;
            usleep(1000);
            continue;
        }
        if (reaped && g_running.load(std::memory_order_acquire)) {
            int idx = static_cast<int>(reinterpret_cast<intptr_t>(reaped->usercontext));
            fill_urb(reaped, buffers[idx].data());
            ioctl(g_fd, USBDEVFS_SUBMITURB, reaped);
        }
    }

    for (int i = 0; i < NUM_URBS; ++i) {
        if (urbs[i]) {
            ioctl(g_fd, USBDEVFS_DISCARDURB, urbs[i]);
            std::free(urbs[i]);
        }
    }
    return nullptr;
}
} // namespace

extern "C" JNIEXPORT jboolean JNICALL
Java_com_mikify_player_UsbAudioNative_nativeStart(
    JNIEnv*, jobject,
    jint fd, jint iface, jint altSetting, jint epAddr,
    jint maxPacketSize, jint sampleRate, jint channels, jint bytesPerSample) {

    if (g_running.load()) {
        g_running.store(false);
        if (g_thread_started) {
            pthread_join(g_thread, nullptr);
            g_thread_started = false;
        }
    }

    g_fd = fd;
    g_iface = iface;
    g_ep_addr = epAddr;
    g_max_packet = maxPacketSize;
    g_sample_rate = sampleRate;
    g_channels = channels;
    g_bytes_per_sample = bytesPerSample;
    g_write_pos.store(0);
    g_read_pos.store(0);
    g_played_frames.store(0);

    usbdevfs_setinterface setif{};
    setif.interface = static_cast<unsigned int>(g_iface);
    setif.altsetting = static_cast<unsigned int>(altSetting);
    if (ioctl(g_fd, USBDEVFS_SETINTERFACE, &setif) < 0) {
        LOGE("USBDEVFS_SETINTERFACE failed for iface %d alt %d", g_iface, altSetting);
        return JNI_FALSE;
    }

    g_running.store(true);
    if (pthread_create(&g_thread, nullptr, usb_iso_thread, nullptr) != 0) {
        g_running.store(false);
        return JNI_FALSE;
    }
    g_thread_started = true;
    LOGI("Started USB ISO stream: %d Hz, %d ch, %d bytes/sample", sampleRate, channels, bytesPerSample);
    return JNI_TRUE;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_mikify_player_UsbAudioNative_nativeWritePcm(JNIEnv* env, jobject, jbyteArray data, jint length) {
    if (!g_running.load(std::memory_order_acquire) || length <= 0) return 0;
    size_t avail = ring_available_write();
    size_t to_write = (static_cast<size_t>(length) <= avail) ? static_cast<size_t>(length) : avail;
    if (to_write == 0) return 0;

    jbyte* ptr = env->GetByteArrayElements(data, nullptr);
    size_t w = g_write_pos.load(std::memory_order_relaxed);
    for (size_t i = 0; i < to_write; ++i) {
        g_ring[(w + i) % RING_CAPACITY] = static_cast<uint8_t>(ptr[i]);
    }
    g_write_pos.store((w + to_write) % RING_CAPACITY, std::memory_order_release);
    env->ReleaseByteArrayElements(data, ptr, JNI_ABORT);
    return static_cast<jint>(to_write);
}

extern "C" JNIEXPORT void JNICALL
Java_com_mikify_player_UsbAudioNative_nativeStop(JNIEnv*, jobject) {
    g_running.store(false);
    if (g_thread_started) {
        pthread_join(g_thread, nullptr);
        g_thread_started = false;
    }
    if (g_fd >= 0 && g_iface >= 0) {
        usbdevfs_setinterface setif{};
        setif.interface = static_cast<unsigned int>(g_iface);
        setif.altsetting = 0;
        ioctl(g_fd, USBDEVFS_SETINTERFACE, &setif);
    }
    g_iface = -1;
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_mikify_player_UsbAudioNative_nativeGetPlayedFrames(JNIEnv*, jobject) {
    return static_cast<jlong>(g_played_frames.load(std::memory_order_relaxed));
}

extern "C" int mikify_usb_is_running() {
    return g_running.load(std::memory_order_acquire) ? 1 : 0;
}

extern "C" int mikify_usb_write_pcm(const uint8_t* data, int length) {
    if (!g_running.load(std::memory_order_acquire) || !data || length <= 0) return 0;
    size_t avail = ring_available_write();
    size_t to_write = (static_cast<size_t>(length) <= avail) ? static_cast<size_t>(length) : avail;
    if (to_write == 0) return 0;
    size_t w = g_write_pos.load(std::memory_order_relaxed);
    for (size_t i = 0; i < to_write; ++i) {
        g_ring[(w + i) % RING_CAPACITY] = data[i];
    }
    g_write_pos.store((w + to_write) % RING_CAPACITY, std::memory_order_release);
    return static_cast<int>(to_write);
}
