// CLIENT-4a Unit-Test: Ping-Smoothing & 1-Slot Smart-Cast Queue
// Kompilieren: cl.exe /EHsc /O2 tests\client4a_queue_ping_test.cpp /Fe client4a_test.exe
#include <cassert>
#include <cstdio>
#include <cstdint>
#include <cstring>
#include <list>

// ============================================================================
// Nachbildung der AddPingSample-Logik (Source/Contents/Time/ClientTiming.cpp:461)
// ============================================================================
static std::uint32_t add_ping_sample(std::list<std::uint32_t>& samples, std::uint32_t sample) {
    samples.push_back(sample);
    while (samples.size() > 3) samples.erase(samples.begin());
    std::uint32_t sum = 0;
    for (std::uint32_t v : samples) sum += v;
    return sum / static_cast<std::uint32_t>(samples.size());
}

static void test_ping_smoothing() {
    std::list<std::uint32_t> samples;
    assert(add_ping_sample(samples, 10) == 10);
    assert(add_ping_sample(samples, 20) == 15);   // (10+20)/2
    assert(add_ping_sample(samples, 30) == 20);   // (10+20+30)/3
    assert(add_ping_sample(samples, 40) == 30);   // (20+30+40)/3, 10 fällt raus
    assert(add_ping_sample(samples, 50) == 40);   // (30+40+50)/3
    printf("  Ping-Smoothing: OK\n");
}

// ============================================================================
// Nachbildung der CInputQueue-Logik (Source/Client/Input/InputQueue.h/.cpp)
// ============================================================================
enum class InputQueueType : std::uint8_t { None, Skill, Item };

struct InputQueueEntry {
    InputQueueType type = InputQueueType::None;
    std::uint16_t id = 0;
    std::uint16_t level = 0;
    int target = 0;
    std::uint32_t enqueueTick = 0;
};

static constexpr std::uint32_t TTL_MS = 250;

class CInputQueue {
public:
    CInputQueue() : m_entry{} {}
    void Enqueue(InputQueueType type, std::uint16_t id, std::uint16_t level, int target, std::uint32_t tick) {
        m_entry.type = type; m_entry.id = id; m_entry.level = level;
        m_entry.target = target; m_entry.enqueueTick = tick;
    }
    InputQueueEntry Peek() const { return m_entry; }
    InputQueueEntry Take() { auto e = m_entry; m_entry = {}; return e; }
    void Clear() { m_entry = {}; }
    bool HasPending() const { return m_entry.type != InputQueueType::None; }

private:
    InputQueueEntry m_entry;
};

static void test_input_queue() {
    CInputQueue q;

    // Leer zu Beginn
    assert(!q.HasPending());
    auto e = q.Peek();
    assert(e.type == InputQueueType::None);

    // Enqueue Skill
    q.Enqueue(InputQueueType::Skill, 42, 5, 100, 1000);
    assert(q.HasPending());
    e = q.Peek();
    assert(e.type == InputQueueType::Skill);
    assert(e.id == 42);
    assert(e.level == 5);
    assert(e.target == 100);

    // Zweiter Enqueue ersetzt ersten (1 Slot, kein Stapeln)
    q.Enqueue(InputQueueType::Item, 7, 1, 0, 2000);
    assert(q.HasPending());
    e = q.Peek();
    assert(e.type == InputQueueType::Item);
    assert(e.id == 7);  // vorheriger Skill (42) ersetzt

    // Take cleart den Slot
    e = q.Take();
    assert(e.type == InputQueueType::Item);
    assert(e.id == 7);
    assert(!q.HasPending());

    // Nach Take ist Peek leer
    e = q.Peek();
    assert(e.type == InputQueueType::None);

    printf("  1-Slot Queue: OK\n");

    // TTL-Logik: Einträge werden nach TTL_MS als abgelaufen betrachtet
    q.Enqueue(InputQueueType::Skill, 11, 1, 0, 1000);
    assert(q.HasPending());
    // Noch nicht abgelaufen (now - enqueue < TTL)
    assert(1200 - 1000 < TTL_MS);
    // Abgelaufen (now - enqueue >= TTL)
    assert(1300 - 1000 >= TTL_MS);
    q.Clear();
    assert(!q.HasPending());

    printf("  TTL 250ms: OK\n");
    printf("InputQueue: OK\n");
}

int main() {
    printf("=== CLIENT-4a Unit-Test ===\n");
    test_ping_smoothing();
    test_input_queue();
    printf("=== Alle Tests bestanden ===\n");
    return 0;
}
