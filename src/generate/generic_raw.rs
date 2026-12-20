/// Owned peripheral token. A token can move between threads, but sharing
/// it would allow concurrent unsynchronized access to the same registers.
pub struct Periph<PER: PeripheralSpec> {
    _marker: marker::PhantomData<*mut PER>,
}

impl<PER: PeripheralSpec> Periph<PER> {
    /// Base address of the device, in bytes. The register block descriptor
    /// lives in ordinary Rust memory, not at this address.
    pub const PTR: *const u8 = PER::ADDRESS as *const u8;

    /// Returns the device base address without accessing the device.
    #[inline(always)]
    pub const fn ptr() -> *const u8 {
        Self::PTR
    }
}

/// A register or cluster borrowed from its parent block. The descriptor
/// holds an address. Dereferencing this view never reads the device.
#[repr(transparent)]
pub struct RegRef<'a, T> {
    inner: T,
    _borrow: marker::PhantomData<&'a T>,
}

impl<'a, T> RegRef<'a, T> {
    #[inline(always)]
    pub(crate) const fn new<B>(_: &'a B, inner: T) -> Self {
        Self {
            inner,
            _borrow: marker::PhantomData,
        }
    }
}

impl<T> core::ops::Deref for RegRef<'_, T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        &self.inner
    }
}

/// A typed register address. The generated accessors keep the borrow of
/// the owning peripheral alive through the returned [`RegRef`].
#[repr(transparent)]
pub struct Reg<REG: RegisterSpec> {
    register: RegisterPtr<REG::Ux>,
    _marker: marker::PhantomData<REG>,
}

impl<REG: RegisterSpec> Reg<REG> {
    /// # Safety
    ///
    /// The address must designate the aligned register described by REG.
    /// Its width, access permissions and lifetime must match the device.
    #[inline(always)]
    pub(crate) const unsafe fn from_ptr(ptr: *mut u8) -> Self {
        Self {
            register: RegisterPtr(ptr.cast()),
            _marker: marker::PhantomData,
        }
    }

    /// Returns the underlying register address without accessing it.
    #[inline(always)]
    pub const fn as_ptr(&self) -> *mut REG::Ux {
        self.register.0
    }
}

// Keep the volatile operations private. The shared Reg implementation
// selects them through the Readable, Writable and Resettable bounds.
#[repr(transparent)]
struct RegisterPtr<T>(*mut T);

impl<T: Copy> RegisterPtr<T> {
    #[inline(always)]
    fn get(&self) -> T {
        // SAFETY: The generated readable register has the alignment and
        // width required by T. The access produces a valid integer.
        unsafe { self.0.read_volatile() }
    }

    #[inline(always)]
    fn set(&self, value: T) {
        // SAFETY: The generated writable register accepts a store of T at
        // this address. No reference to device memory is formed.
        unsafe { self.0.write_volatile(value) }
    }
}
