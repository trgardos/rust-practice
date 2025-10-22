# Rust Playground vs. Local Toolchain: Architectural Decision

**Date:** October 22, 2025
**Context:** Choosing code execution strategy for DS210 Rust Learning Platform

---

## 🎯 Approach Comparison

### Option 1: Rust Playground (Current Approach)

#### ✅ Pros

1. **Zero Infrastructure Requirements**
   - No Rust toolchain installation needed on server
   - No compilation servers or sandboxing setup
   - Can run on minimal hosting (just serves HTML)

2. **Security**
   - Sandbox handled by Rust Playground infrastructure
   - No risk of malicious student code affecting your server
   - No need to implement containerization

3. **Maintenance**
   - Zero maintenance of Rust versions/updates
   - Playground team handles all updates
   - No security patches needed for compiler

4. **Cost**
   - Much cheaper hosting (static site / basic app server)
   - No CPU-intensive compilation on your dime
   - Can use free/low-tier hosting ($5-10/month)

5. **Reliability**
   - Playground is maintained by Mozilla/Rust team
   - High uptime and availability
   - Battle-tested infrastructure

6. **Familiarity**
   - Students already know playground.rust-lang.org
   - Consistent interface across learning materials
   - Can share playground links easily

#### ❌ Cons

1. **Limited Integration**
   - Cannot directly capture compilation output
   - Students must manually copy/paste code to submit
   - Cannot automatically run tests on student code

2. **No Automated Testing**
   - Cannot implement hidden test cases
   - Cannot auto-grade submissions
   - Cannot provide instant feedback on correctness

3. **External Dependency**
   - Depends on playground.rust-lang.org being up
   - Subject to their rate limits/availability
   - Network latency for students

4. **Limited Analytics**
   - Cannot track compilation errors in detail
   - Cannot analyze common mistakes automatically
   - Less data for instructor insights

5. **Grading Workflow**
   - Instructors must manually run/test student code
   - No automated feedback loop
   - More time-intensive for large classes

---

### Option 2: Monaco Editor + Local Rust Toolchain

#### ✅ Pros

1. **Full Control & Integration**
   - Direct capture of stdout/stderr/compilation errors
   - Seamless submission workflow (no copy/paste)
   - Can track every compilation attempt

2. **Automated Testing & Grading**
   - Run hidden test cases against submissions
   - Instant feedback on correctness
   - Can implement auto-grading
   - Unit test integration

3. **Rich Analytics**
   - Track compilation errors by type
   - Identify common student mistakes
   - Monitor progress in real-time
   - Detailed submission history

4. **Enhanced Features**
   - Code linting and formatting
   - Real-time syntax checking
   - Custom compiler flags/settings
   - Plagiarism detection possible

5. **Educational Value**
   - Students see actual compiler errors
   - Learn from mistake patterns
   - Immediate feedback cycle
   - Can implement progressive hints

6. **Independence**
   - No external dependencies
   - Works offline/in classroom
   - Full customization of experience
   - No rate limits

#### ❌ Cons

1. **Security Challenges** ⚠️ **CRITICAL**
   - **Must sandbox untrusted code** (Docker, systemd-nspawn, gVisor)
   - Risk of malicious code execution
   - Resource exhaustion attacks (infinite loops, fork bombs)
   - Potential server compromise if not properly isolated

2. **Infrastructure Complexity**
   - Must install/maintain Rust toolchain
   - Need compilation queue system
   - Must handle timeouts (30s limit per compilation?)
   - Need load balancing for concurrent requests

3. **Resource Requirements**
   - CPU-intensive operations (each compilation)
   - Memory overhead (multiple concurrent compilations)
   - Disk I/O for cargo cache
   - Much more expensive hosting ($50-200/month vs $5-10)

4. **Operational Overhead**
   - Rust version updates needed
   - Security patches required
   - Monitoring compilation server health
   - Handling edge cases (OOM, timeouts)

5. **Scalability Concerns**
   - 30 students compiling simultaneously = high load
   - Need to queue/throttle compilation requests
   - Potential bottleneck during assignment deadlines
   - May need multiple compilation servers

6. **Implementation Complexity**
   - Containerization setup (Docker/Podman)
   - Compilation API endpoint
   - Queue management (Redis + background workers)
   - Error handling and logging
   - Resource limits enforcement

---

## 📊 Recommendation Matrix

| Factor | Playground | Local Toolchain |
|--------|-----------|----------------|
| **Setup Complexity** | ⭐⭐⭐⭐⭐ Trivial | ⭐⭐ Complex |
| **Security** | ⭐⭐⭐⭐⭐ Handled | ⭐⭐ Requires expertise |
| **Cost** | ⭐⭐⭐⭐⭐ $5-10/mo | ⭐⭐ $50-200/mo |
| **Auto-grading** | ⭐ Manual | ⭐⭐⭐⭐⭐ Full automation |
| **Student Analytics** | ⭐⭐ Limited | ⭐⭐⭐⭐⭐ Rich data |
| **Maintenance** | ⭐⭐⭐⭐⭐ None | ⭐⭐ Ongoing |
| **Scalability** | ⭐⭐⭐⭐⭐ Unlimited | ⭐⭐⭐ Limited by server |

---

## 🎓 Recommendation for DS210 Course

### Decision: Start with Playground (Current), Upgrade Later

**Reasoning:**

1. **Class Size**: For ~30-50 students, manual grading is manageable
2. **Learning Focus**: The goal is teaching Rust, not building infrastructure
3. **Time to Market**: Get the platform working quickly for students
4. **Budget**: University/personal projects benefit from low costs
5. **Risk**: Avoid security vulnerabilities in production

### Phase 2 Enhancement (if needed):

If manual grading becomes too time-consuming:
- Add **limited server-side compilation** for final submissions only
- Use **Docker** with strict resource limits
- Implement **async job queue** (not real-time compilation)
- Students still work in playground, but final submit compiles server-side

---

## 🛠️ Hybrid Approach (Best of Both Worlds)

### Student Workflow:
1. Work in embedded Rust Playground (fast, safe)
2. Click "Submit for Grading"
3. Code sent to server queue
4. Server compiles in Docker sandbox with test cases
5. Results returned asynchronously (1-2 min delay acceptable)
6. Student sees test results, can resubmit

### Benefits:
- **Security**: Sandboxed compilation
- **UX**: No slowdown during development
- **Scalable**: Queue handles load
- **Cost-effective**: Smaller server needed

---

## 💡 Final Recommendation

**Keep the Playground approach** for now because:

1. ✅ Building an MVP for a course
2. ✅ Security is paramount with student code
3. ✅ Budget constraints for hosting
4. ✅ Focus on teaching, not infrastructure
5. ✅ Manual grading is acceptable for smaller classes

**Consider local toolchain if:**
- Class size > 100 students
- Need automated grading for quizzes
- Have budget for dedicated servers
- Have DevOps expertise for security
- Want rich analytics for research

---

## 🔮 Future Considerations

### If Implementing Local Toolchain Later:

**Security Stack:**
```
Docker Container
├── Resource Limits (CPU: 1 core, RAM: 512MB, Time: 30s)
├── Network Disabled
├── Read-only filesystem (except /tmp)
├── Drop all capabilities
└── Non-root user execution
```

**Technology Stack:**
- **Containerization**: Docker with strict cgroups limits
- **Queue**: Redis + Tokio async workers
- **Storage**: PostgreSQL for compilation results
- **Monitoring**: Prometheus + Grafana for resource usage
- **Rate Limiting**: Per-user compilation quotas

**Estimated Costs:**
- Development: 40-60 hours
- Hosting: $100-200/month (DigitalOcean, AWS)
- Maintenance: 2-4 hours/month

---

## 📝 Decision Log

**October 22, 2025**: Decided to stick with Playground-only approach for MVP. Will revisit if class size grows or auto-grading becomes critical requirement.

**Implementation Status**: ✅ Playground integrated, working well with 7 sample assignments. Students can work in playground, copy final code to textarea for submission.
