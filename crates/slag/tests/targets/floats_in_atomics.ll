target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%struct.RWByteAddressBuffer = type { i32 }
%"class.RWTexture2D<float>" = type { float }
%dx.types.Handle = type { i8* }

@shared_place = addrspace(3) global float undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare i32 @dx.op.atomicCompareExchange.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #2

define void @move() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %5 = bitcast float 0.000000e+00 to i32
  %6 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 2, i32 %4, i32 0, i32 undef, i32 %5)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %7 = bitcast i32 %6 to float
  %8 = add i32 %4, 1
  %9 = bitcast float %7 to i32
  %10 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 8, i32 %8, i32 0, i32 undef, i32 %9)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %11 = bitcast float 1.500000e+00 to i32
  %12 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 8, i32 %4, i32 0, i32 undef, i32 %11)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %13 = bitcast i32 %12 to float
  %14 = fadd fast float %7, %13
  %15 = bitcast float 2.500000e+00 to i32
  %16 = bitcast float 5.000000e-01 to i32
  %17 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %1, i32 %4, i32 0, i32 undef, i32 %16, i32 %15)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  %18 = bitcast i32 %17 to float
  %19 = fadd fast float %14, %18
  %20 = bitcast float %19 to i32
  %21 = bitcast float addrspace(3)* @shared_place to i32 addrspace(3)*
  %22 = atomicrmw xchg i32 addrspace(3)* %21, i32 %20 seq_cst
  %23 = atomicrmw or i32 addrspace(3)* %21, i32 %5 seq_cst
  %24 = bitcast i32 %23 to float
  %25 = fadd fast float %19, %24
  %26 = mul i32 4, %4
  %27 = bitcast float %25 to i32
  %28 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 8, i32 %26, i32 undef, i32 undef, i32 %27)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %29 = bitcast i32 %28 to float
  %30 = fadd fast float %25, %29
  %31 = bitcast float %30 to i32
  %32 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %2, i32 %26, i32 undef, i32 undef, i32 %31, i32 1065353216)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  %33 = bitcast i32 %32 to float
  %34 = fadd fast float %30, %33
  %35 = bitcast float %34 to i32
  %36 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %3, i32 8, i32 %4, i32 %4, i32 undef, i32 %35)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  %37 = bitcast i32 %36 to float
  %38 = add i32 %4, 2
  %39 = fadd fast float %34, %37
  %40 = bitcast float %39 to i32
  %41 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %1, i32 8, i32 %38, i32 0, i32 undef, i32 %40)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6, !8, !9}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"places", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{i32 1, %struct.RWByteAddressBuffer* undef, !"raw", i32 0, i32 1, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!9 = !{i32 2, %"class.RWTexture2D<float>"* undef, !"image", i32 0, i32 2, i32 1, i32 2, i1 false, i1 false, i1 false, !10}
!10 = !{i32 0, i32 9}
!11 = !{void ()* @move, !"move", null, !4, !12}
!12 = !{i32 0, i64 16, i32 4, !13}
!13 = !{i32 4, i32 1, i32 1}
