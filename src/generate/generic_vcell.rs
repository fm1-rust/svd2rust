/// Generic peripheral accessor
pub struct Periph<PER: PeripheralSpec> {
    _marker: marker::PhantomData<PER>,
}

impl<PER: PeripheralSpec> Periph<PER> {
    ///Pointer to the register block
    pub const PTR: *const PER::RB = PER::ADDRESS as *const _;

    ///Return the pointer to the register block
    #[inline(always)]
    pub const fn ptr() -> *const PER::RB {
        Self::PTR
    }
}

impl<PER: PeripheralSpec> core::ops::Deref for Periph<PER> {
    type Target = PER::RB;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*Self::PTR }
    }
}

/// This structure provides volatile access to registers.
#[repr(transparent)]
pub struct Reg<REG: RegisterSpec> {
    register: vcell::VolatileCell<REG::Ux>,
    _marker: marker::PhantomData<REG>,
}

unsafe impl<REG: RegisterSpec> Send for Reg<REG> where REG::Ux: Send {}

impl<REG: RegisterSpec> Reg<REG> {
    /// Returns the underlying memory address of register.
    ///
    /// ```ignore
    /// let reg_ptr = periph.reg.as_ptr();
    /// ```
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut REG::Ux {
        self.register.as_ptr()
    }
}
